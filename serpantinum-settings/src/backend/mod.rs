pub mod audio;
pub mod compositor;
pub mod gamma;
pub mod shell_ipc;
pub mod sysinfo;

use crate::config::schema::{AudioEqState, SerpantinumSettings};
use crate::config::watcher::{WatchEvent, spawn_config_watcher};
use crate::config::{SerpantinumPaths, load_eq_state, write_atomic};
use audio::AudioProcessorStatus;
use compositor::{CompositorKind, MonitorInfo};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::SystemSpecs;
use tokio::runtime::Runtime;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum BackendCmd {
    SaveSettingsDebounced(SerpantinumSettings),
    SaveSettingsImmediate(SerpantinumSettings),
    ApplyGamma {
        monitor: Option<String>,
        enabled: bool,
        temp: f64,
        auto_mode: bool,
        lat: f64,
        lon: f64,
    },
    ApplyMonitorPower {
        monitor: MonitorInfo,
        enabled: bool,
    },
    ApplyMonitorScale {
        monitor: MonitorInfo,
        scale: f64,
    },
    RefreshMonitors,
    ApplyAudioEq(AudioEqState),
    SetSystemVolume(u32),
    ToggleSystemMute,
    RunAudioChannelTest(bool),
    RefreshAudioStatus,
    ReloadThemeColors,
    TriggerMatugen(String),
    ApplyAppTheming(Vec<String>),
    SendTestNotification,
    TestOsd,
    ToggleLauncher,
    OpenExternal(String),
    RefreshSysInfo,
    SaveLastTab(String),
}

#[derive(Debug, Clone)]
pub enum BackendEvent {
    ExternalSettingsLoaded(SerpantinumSettings, String),
    ExternalEqLoaded(AudioEqState),
    ThemeColorsReloaded,
    MonitorsDetected(Vec<MonitorInfo>),
    AudioStatusUpdated(AudioProcessorStatus),
    SysInfoUpdated(SystemSpecs),
    StatusBanner(String),
}

pub struct BackendBridge {
    cmd_tx: mpsc::UnboundedSender<BackendCmd>,
    evt_rx: mpsc::UnboundedReceiver<BackendEvent>,
    last_written_settings: Arc<Mutex<String>>,
    pending_settings_for_exit: Arc<Mutex<Option<SerpantinumSettings>>>,
    paths: SerpantinumPaths,
    _runtime: Runtime,
}

impl BackendBridge {
    pub fn start(
        paths: SerpantinumPaths,
        compositor: CompositorKind,
        initial_written_json: String,
        egui_ctx: Option<egui::Context>,
    ) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("serp-backend")
            .build()
            .expect("failed to start tokio runtime");

        let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<BackendCmd>();
        let (evt_tx, evt_rx) = mpsc::unbounded_channel::<BackendEvent>();
        let (watch_tx, mut watch_rx) = mpsc::unbounded_channel::<WatchEvent>();

        let last_written_settings = Arc::new(Mutex::new(initial_written_json));
        let pending_settings_for_exit = Arc::new(Mutex::new(None));

        let paths_clone = paths.clone();
        let last_written_clone = Arc::clone(&last_written_settings);
        let pending_exit_clone = Arc::clone(&pending_settings_for_exit);
        let ctx_clone = egui_ctx.clone();

        let notify_ui = move |tx: &mpsc::UnboundedSender<BackendEvent>, evt: BackendEvent| {
            let _ = tx.send(evt);
            if let Some(ctx) = &ctx_clone {
                ctx.request_repaint();
            }
        };

        // Keep watcher alive inside background task
        let watcher_paths = paths.clone();

        runtime.spawn(async move {
            let _watcher = spawn_config_watcher(&watcher_paths, watch_tx).ok();

            let mut debounce_deadline: Option<tokio::time::Instant> = None;
            let mut pending_settings: Option<SerpantinumSettings> = None;
            let mut last_local_eq_write = tokio::time::Instant::now() - Duration::from_secs(10);

            loop {
                let sleep_fut = async {
                    match debounce_deadline {
                        Some(dl) => tokio::time::sleep_until(dl).await,
                        None => std::future::pending::<()>().await,
                    }
                };

                tokio::select! {
                    _ = sleep_fut => {
                        debounce_deadline = None;
                        if let Some(cfg) = pending_settings.take() {
                            persist_settings(&paths_clone, &cfg, &last_written_clone);
                            *pending_exit_clone.lock().unwrap() = None;
                        }
                    }
                    Some(w_evt) = watch_rx.recv() => {
                        match w_evt {
                            WatchEvent::SettingsChanged => {
                                // Ignore self-writes or while a local debounce is in flight
                                if pending_settings.is_some() {
                                    continue;
                                }
                                if let Ok(raw) = tokio::fs::read_to_string(&paths_clone.settings_json).await {
                                    let trimmed = raw.trim();
                                    if trimmed.is_empty() {
                                        continue;
                                    }
                                    if let Ok(parsed) = serde_json::from_str::<SerpantinumSettings>(trimmed) {
                                        let normalized = serde_json::to_string_pretty(&parsed).unwrap_or_default();
                                        let is_self = {
                                            let guard = last_written_clone.lock().unwrap();
                                            guard.trim() == normalized.trim()
                                        };
                                        if !is_self {
                                            *last_written_clone.lock().unwrap() = normalized.clone();
                                            notify_ui(&evt_tx, BackendEvent::ExternalSettingsLoaded(parsed, normalized));
                                        }
                                    }
                                }
                            }
                            WatchEvent::EqStateChanged => {
                                if last_local_eq_write.elapsed() < Duration::from_millis(800) {
                                    continue;
                                }
                                let dummy = SerpantinumSettings::default();
                                let eq = load_eq_state(&paths_clone, &dummy);
                                notify_ui(&evt_tx, BackendEvent::ExternalEqLoaded(eq));
                            }
                            WatchEvent::ThemeColorsChanged => {
                                notify_ui(&evt_tx, BackendEvent::ThemeColorsReloaded);
                            }
                        }
                    }
                    maybe_cmd = cmd_rx.recv() => {
                        let Some(cmd) = maybe_cmd else { break };
                        match cmd {
                            BackendCmd::SaveSettingsDebounced(cfg) => {
                                *pending_exit_clone.lock().unwrap() = Some(cfg.clone());
                                pending_settings = Some(cfg);
                                debounce_deadline = Some(tokio::time::Instant::now() + Duration::from_millis(200));
                            }
                            BackendCmd::SaveSettingsImmediate(cfg) => {
                                debounce_deadline = None;
                                pending_settings = None;
                                *pending_exit_clone.lock().unwrap() = None;
                                persist_settings(&paths_clone, &cfg, &last_written_clone);
                            }
                            BackendCmd::ApplyGamma { monitor, enabled, temp, auto_mode, lat, lon } => {
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::spawn(async move {
                                    let res = gamma::apply_gamma(
                                        monitor.as_deref(),
                                        enabled,
                                        temp,
                                        auto_mode,
                                        lat,
                                        lon,
                                    ).await;
                                    let msg = match res {
                                        Ok(s) => s,
                                        Err(e) => e,
                                    };
                                    let _ = evt_tx2.send(BackendEvent::StatusBanner(msg));
                                    if let Some(c) = ctx2 { c.request_repaint(); }
                                });
                            }
                            BackendCmd::ApplyMonitorPower { monitor, enabled } => {
                                let comp = compositor.clone();
                                tokio::spawn(async move {
                                    compositor::apply_monitor_power(&comp, &monitor, enabled).await;
                                });
                            }
                            BackendCmd::ApplyMonitorScale { monitor, scale } => {
                                let comp = compositor.clone();
                                tokio::spawn(async move {
                                    compositor::apply_monitor_scale(&comp, &monitor, scale).await;
                                });
                            }
                            BackendCmd::RefreshMonitors => {
                                let comp = compositor.clone();
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::spawn(async move {
                                    let mons = compositor::query_monitors(&comp).await;
                                    let _ = evt_tx2.send(BackendEvent::MonitorsDetected(mons));
                                    if let Some(c) = ctx2 { c.request_repaint(); }
                                });
                            }
                            BackendCmd::ApplyAudioEq(eq) => {
                                last_local_eq_write = tokio::time::Instant::now();
                                let p = paths_clone.clone();
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::spawn(async move {
                                    if let Ok(msg) = audio::apply_eq_state(&p, &eq).await {
                                        let _ = evt_tx2.send(BackendEvent::StatusBanner(msg));
                                        if let Some(c) = ctx2 { c.request_repaint(); }
                                    }
                                });
                            }
                            BackendCmd::SetSystemVolume(pct) => {
                                tokio::spawn(async move {
                                    audio::set_system_volume_percent(pct).await;
                                });
                            }
                            BackendCmd::ToggleSystemMute => {
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::spawn(async move {
                                    audio::toggle_system_mute().await;
                                    let st = audio::probe_audio_status().await;
                                    let _ = evt_tx2.send(BackendEvent::AudioStatusUpdated(st));
                                    if let Some(c) = ctx2 { c.request_repaint(); }
                                });
                            }
                            BackendCmd::RunAudioChannelTest(start) => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    audio::run_channel_test(&p, start).await;
                                });
                            }
                            BackendCmd::RefreshAudioStatus => {
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::spawn(async move {
                                    let st = audio::probe_audio_status().await;
                                    let _ = evt_tx2.send(BackendEvent::AudioStatusUpdated(st));
                                    if let Some(c) = ctx2 { c.request_repaint(); }
                                });
                            }
                            BackendCmd::ReloadThemeColors => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    shell_ipc::reload_theme_colors(&p).await;
                                });
                            }
                            BackendCmd::TriggerMatugen(mode) => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    shell_ipc::trigger_matugen_for_current_wallpaper(&p, &mode).await;
                                });
                            }
                            BackendCmd::ApplyAppTheming(apps) => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    shell_ipc::apply_app_theming(&p, &apps).await;
                                });
                            }
                            BackendCmd::SendTestNotification => {
                                tokio::spawn(async move {
                                    shell_ipc::send_test_notification().await;
                                });
                            }
                            BackendCmd::TestOsd => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    shell_ipc::test_osd(&p).await;
                                });
                            }
                            BackendCmd::ToggleLauncher => {
                                let p = paths_clone.clone();
                                tokio::spawn(async move {
                                    shell_ipc::toggle_launcher(&p).await;
                                });
                            }
                            BackendCmd::OpenExternal(target) => {
                                tokio::spawn(async move {
                                    shell_ipc::open_url_or_path(&target).await;
                                });
                            }
                            BackendCmd::RefreshSysInfo => {
                                let dir = paths_clone.serpantinum_dir.clone();
                                let evt_tx2 = evt_tx.clone();
                                let ctx2 = egui_ctx.clone();
                                tokio::task::spawn_blocking(move || {
                                    let specs = SystemSpecs::collect(dir.as_deref());
                                    let _ = evt_tx2.send(BackendEvent::SysInfoUpdated(specs));
                                    if let Some(c) = ctx2 { c.request_repaint(); }
                                });
                            }
                            BackendCmd::SaveLastTab(tab_key) => {
                                let p = paths_clone.last_tab_txt.clone();
                                let _ = write_atomic(&p, &tab_key);
                            }
                        }
                    }
                }
            }
        });

        Self {
            cmd_tx,
            evt_rx,
            last_written_settings,
            pending_settings_for_exit,
            paths,
            _runtime: runtime,
        }
    }

    pub fn send(&self, cmd: BackendCmd) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn try_recv(&mut self) -> Option<BackendEvent> {
        self.evt_rx.try_recv().ok()
    }

    /// Ensures any pending debounced write is flushed synchronously before window close.
    pub fn flush_on_exit(&self) {
        if let Some(cfg) = self.pending_settings_for_exit.lock().unwrap().take() {
            persist_settings(&self.paths, &cfg, &self.last_written_settings);
        }
    }
}

fn persist_settings(
    paths: &SerpantinumPaths,
    cfg: &SerpantinumSettings,
    last_written: &Arc<Mutex<String>>,
) {
    if let Ok(pretty) = serde_json::to_string_pretty(cfg) {
        let mut guard = last_written.lock().unwrap();
        if *guard == pretty {
            return;
        }
        *guard = pretty.clone();
        drop(guard);
        let _ = write_atomic(&paths.settings_json, &pretty);
    }
}

pub fn monitors_from_config(cfg: &SerpantinumSettings) -> Vec<MonitorInfo> {
    let mut map: BTreeMap<String, MonitorInfo> = BTreeMap::new();
    for (name, m) in &cfg.display.monitors {
        map.insert(
            name.clone(),
            MonitorInfo {
                name: name.clone(),
                width: 1920,
                height: 1080,
                framerate: 60,
                scale: m.scale,
                active: m.power_enabled,
            },
        );
    }
    if map.is_empty() {
        map.insert(
            "eDP-1".into(),
            MonitorInfo {
                name: "eDP-1".into(),
                width: 1920,
                height: 1080,
                framerate: 60,
                scale: 1.0,
                active: true,
            },
        );
    }
    map.into_values().collect()
}
