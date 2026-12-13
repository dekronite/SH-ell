use chrono::{DateTime, Local, NaiveTime, TimeZone, Utc};
use std::process::Stdio;
use tokio::process::Command;
use zbus::Connection;

pub fn sanitize_dbus_output_name(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

pub fn kelvin_from_slider(temp: f64) -> u16 {
    if temp >= 1000.0 {
        temp.round().clamp(1000.0, 10000.0) as u16
    } else {
        (6500.0 - (temp / 100.0) * (6500.0 - 2500.0))
            .round()
            .clamp(1000.0, 10000.0) as u16
    }
}

/// Apply display gamma state via `org.serpantinum.Gamma` over session D-Bus, falling back to
/// `serpantinum-gamma` CLI if D-Bus activation or method call is unavailable.
pub async fn apply_gamma(
    monitor: Option<&str>,
    enabled: bool,
    temp_slider: f64,
    auto_mode: bool,
    lat: f64,
    lon: f64,
) -> Result<String, String> {
    let kelvin = kelvin_from_slider(temp_slider);
    let output_path = match monitor {
        Some(m) if !m.trim().is_empty() => format!("/outputs/{}", sanitize_dbus_output_name(m.trim())),
        _ => "/".to_string(),
    };

    // Prefer direct session D-Bus IPC to org.serpantinum.Gamma
    if let Ok(conn) = Connection::session().await {
        if !enabled {
            let _ = set_gamma_dbus_property(&conn, &output_path, "Temperature", 6500u16).await;
            let _ = set_gamma_schedule_auto(&conn, &output_path, false).await;
            return Ok(format!("Reset gamma via D-Bus on {output_path}"));
        }

        if auto_mode {
            let _ = configure_gamma_schedule_dbus(&conn, &output_path, kelvin, lat, lon).await;
            return Ok(format!(
                "Enabled auto schedule (night {kelvin}K) via D-Bus on {output_path}"
            ));
        } else if set_gamma_dbus_property(&conn, &output_path, "Temperature", kelvin)
            .await
            .is_ok()
        {
            let _ = set_gamma_schedule_auto(&conn, &output_path, false).await;
            return Ok(format!("Set {kelvin}K via D-Bus on {output_path}"));
        }
    }

    // Fallback to `serpantinum-gamma` CLI
    apply_gamma_cli(monitor, enabled, kelvin, auto_mode, lat, lon).await
}

async fn set_gamma_dbus_property<V: Into<zbus::zvariant::Value<'static>>>(
    conn: &Connection,
    path: &str,
    prop: &str,
    val: V,
) -> zbus::Result<()> {
    let proxy = zbus::Proxy::new(conn, "org.serpantinum.Gamma", path, "org.freedesktop.DBus.Properties").await?;
    let val: zbus::zvariant::Value<'static> = val.into();
    let _: () = proxy.call("Set", &("org.serpantinum.Gamma", prop, val)).await?;
    Ok(())
}

async fn set_gamma_schedule_auto(conn: &Connection, path: &str, auto: bool) -> zbus::Result<()> {
    let proxy = zbus::Proxy::new(conn, "org.serpantinum.Gamma", path, "org.freedesktop.DBus.Properties").await?;
    let val = zbus::zvariant::Value::from(auto);
    let _: () = proxy
        .call("Set", &("org.serpantinum.Gamma.Schedule", "Auto", val))
        .await?;
    Ok(())
}

async fn configure_gamma_schedule_dbus(
    conn: &Connection,
    path: &str,
    night_k: u16,
    lat: f64,
    lon: f64,
) -> zbus::Result<()> {
    let props = zbus::Proxy::new(conn, "org.serpantinum.Gamma", path, "org.freedesktop.DBus.Properties").await?;
    let sched = zbus::Proxy::new(conn, "org.serpantinum.Gamma", path, "org.serpantinum.Gamma.Schedule").await?;

    if lat.abs() < 1e-6 && lon.abs() < 1e-6 {
        let _: () = sched.call("ClearLocation", &()).await?;
    } else {
        let _: () = sched.call("SetLocation", &(lat, lon)).await?;
    }
    let _: () = props
        .call(
            "Set",
            &(
                "org.serpantinum.Gamma.Schedule",
                "DayTemperature",
                zbus::zvariant::Value::from(6500u16),
            ),
        )
        .await?;
    let _: () = props
        .call(
            "Set",
            &(
                "org.serpantinum.Gamma.Schedule",
                "NightTemperature",
                zbus::zvariant::Value::from(night_k),
            ),
        )
        .await?;
    let _: () = props
        .call(
            "Set",
            &(
                "org.serpantinum.Gamma.Schedule",
                "Auto",
                zbus::zvariant::Value::from(true),
            ),
        )
        .await?;
    Ok(())
}

async fn apply_gamma_cli(
    monitor: Option<&str>,
    enabled: bool,
    kelvin: u16,
    auto_mode: bool,
    lat: f64,
    lon: f64,
) -> Result<String, String> {
    if !command_exists("serpantinum-gamma").await {
        return Err("serpantinum-gamma not installed in PATH".to_string());
    }

    if !enabled {
        let mut args = vec!["reset".to_string()];
        if let Some(m) = monitor.filter(|m| !m.is_empty()) {
            args.push("--output".into());
            args.push(m.into());
        }
        let _ = run_gamma_cmd(&args).await;
        return Ok("Reset gamma via serpantinum-gamma".to_string());
    }

    // Ensure daemon is started
    let running = Command::new("serpantinum-gamma")
        .arg("running")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false);
    if !running {
        let _ = run_gamma_cmd(&["start".into()]).await;
    }

    if auto_mode {
        if lat.abs() < 1e-6 && lon.abs() < 1e-6 {
            let _ = run_gamma_cmd(&["location".into(), "clear".into()]).await;
        } else {
            let _ = run_gamma_cmd(&["location".into(), lat.to_string(), lon.to_string()]).await;
        }
        let _ = run_gamma_cmd(&["fallback".into(), "06:30".into(), "19:00".into()]).await;
        let mut args = vec![
            "auto".into(),
            "on".into(),
            "--day".into(),
            "6500".into(),
            "--night".into(),
            kelvin.to_string(),
        ];
        if let Some(m) = monitor.filter(|m| !m.is_empty()) {
            args.push("--output".into());
            args.push(m.into());
        }
        run_gamma_cmd(&args).await?;
        Ok(format!("Enabled auto schedule ({kelvin}K)"))
    } else {
        let mut args = vec!["set".into(), "--temperature".into(), kelvin.to_string()];
        if let Some(m) = monitor.filter(|m| !m.is_empty()) {
            args.push("--output".into());
            args.push(m.into());
        }
        run_gamma_cmd(&args).await?;
        Ok(format!("Applied {kelvin}K via serpantinum-gamma"))
    }
}

async fn run_gamma_cmd(args: &[String]) -> Result<(), String> {
    let out = Command::new("serpantinum-gamma")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .await
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

async fn command_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .map(|s| s.success())
        .unwrap_or(false)
}

/// NOAA solar sunrise/sunset calculation (ported from DisplayMainState.qml).
pub fn calculate_sun_times(lat: f64, lon: f64) -> Option<(DateTime<Local>, DateTime<Local>)> {
    let now = Local::now();
    if lat.abs() < 1e-6 && lon.abs() < 1e-6 {
        let d = now.date_naive();
        let sr = Local
            .from_local_datetime(&d.and_time(NaiveTime::from_hms_opt(6, 30, 0)?))
            .single()?;
        let ss = Local
            .from_local_datetime(&d.and_time(NaiveTime::from_hms_opt(19, 0, 0)?))
            .single()?;
        return Some((sr, ss));
    }

    let rad = std::f64::consts::PI / 180.0;
    let deg = 180.0 / std::f64::consts::PI;

    let d_naive = now.date_naive();
    let noon_utc = Utc
        .from_utc_datetime(&d_naive.and_time(NaiveTime::from_hms_opt(12, 0, 0)?))
        .timestamp_millis() as f64;
    let d = (noon_utc - 946_728_000_000.0) / 86_400_000.0;

    let mut m = (357.529 + 0.985_600_28 * d) % 360.0;
    if m < 0.0 {
        m += 360.0;
    }

    let mut l = (280.459 + 0.985_647_36 * d) % 360.0;
    if l < 0.0 {
        l += 360.0;
    }

    let mut lambda = (l + 1.915 * (m * rad).sin() + 0.020 * (2.0 * m * rad).sin()) % 360.0;
    if lambda < 0.0 {
        lambda += 360.0;
    }

    let eps = 23.439 - 0.000_000_36 * d;
    let sin_dec = (eps * rad).sin() * (lambda * rad).sin();
    let cos_dec = (1.0 - sin_dec * sin_dec).max(0.0).sqrt();

    let alt0 = -0.833 * rad;
    let lat_rad = lat * rad;
    let cos_h = (alt0.sin() - lat_rad.sin() * sin_dec) / (lat_rad.cos() * cos_dec);
    if !(-1.0..=1.0).contains(&cos_h) {
        return None;
    }

    let h0 = cos_h.acos() * deg;
    let ra = (((eps * rad).cos() * (lambda * rad).sin()).atan2((lambda * rad).cos()) * deg)
        .rem_euclid(360.0);
    let gmst = (280.460_618_37 + 360.985_647_366_29 * d).rem_euclid(360.0);

    let mut noon_diff = (ra - gmst - lon) % 360.0;
    if noon_diff > 180.0 {
        noon_diff -= 360.0;
    }
    if noon_diff < -180.0 {
        noon_diff += 360.0;
    }

    let solar_noon_utc_hours = 12.0 + (noon_diff / 15.0);
    let sunrise_utc_hours = solar_noon_utc_hours - (h0 / 15.0);
    let sunset_utc_hours = solar_noon_utc_hours + (h0 / 15.0);

    let midnight_utc = Utc.from_utc_datetime(&d_naive.and_hms_opt(0, 0, 0)?);
    let sr_ms = (sunrise_utc_hours * 3_600_000.0).round() as i64;
    let ss_ms = (sunset_utc_hours * 3_600_000.0).round() as i64;

    let sr = (midnight_utc + chrono::Duration::milliseconds(sr_ms)).with_timezone(&Local);
    let ss = (midnight_utc + chrono::Duration::milliseconds(ss_ms)).with_timezone(&Local);
    Some((sr, ss))
}
