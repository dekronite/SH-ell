pub mod about;
pub mod audio;
pub mod bar;
pub mod display;
pub mod dock;
pub mod general;
pub mod idle;
pub mod launcher;
pub mod notifications;
pub mod osd;
pub mod screenshot;
pub mod theme;
pub mod welcome;
pub mod wellbeing;

use crate::search::SearchEntry;

#[derive(Debug, Clone)]
pub struct SubTabDef {
    pub key: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub group_parent: Option<usize>,
    pub is_group: bool,
    pub first_leaf: usize,
    pub child_count: usize,
}

#[derive(Debug, Clone)]
pub struct TabDef {
    pub key: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    pub separator_before: bool,
    pub subtabs: Vec<SubTabDef>,
}

pub fn build_tabs_model() -> Vec<TabDef> {
    vec![
        TabDef {
            key: "welcome",
            title: "Welcome",
            icon: "󰋜",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "general",
            title: "General",
            icon: "󰒓",
            separator_before: false,
            subtabs: vec![
                SubTabDef {
                    key: "general_main",
                    title: "General",
                    icon: "󰒓",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 0,
                    child_count: 0,
                },
                SubTabDef {
                    key: "general_presets",
                    title: "Presets",
                    icon: "󰆓",
                    group_parent: None,
                    is_group: true,
                    first_leaf: 2,
                    child_count: 2,
                },
                SubTabDef {
                    key: "general_presets_personal",
                    title: "Personal",
                    icon: "󰀄",
                    group_parent: Some(1),
                    is_group: false,
                    first_leaf: 2,
                    child_count: 0,
                },
                SubTabDef {
                    key: "general_presets_community",
                    title: "Community",
                    icon: "󰡉",
                    group_parent: Some(1),
                    is_group: false,
                    first_leaf: 3,
                    child_count: 0,
                },
                SubTabDef {
                    key: "general_weather",
                    title: "Weather",
                    icon: "󰖕",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 4,
                    child_count: 0,
                },
            ],
        },
        TabDef {
            key: "display",
            title: "Display",
            icon: "󰃠",
            separator_before: false,
            subtabs: vec![
                SubTabDef {
                    key: "display_general",
                    title: "Display",
                    icon: "󰍹",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 0,
                    child_count: 0,
                },
                SubTabDef {
                    key: "display_widgets",
                    title: "Widgets",
                    icon: "󰕰",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 1,
                    child_count: 0,
                },
                SubTabDef {
                    key: "display_lockscreen",
                    title: "Lock screen",
                    icon: "󰌾",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 2,
                    child_count: 0,
                },
            ],
        },
        TabDef {
            key: "audio",
            title: "Audio",
            icon: "󰓃",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "theme",
            title: "Theme",
            icon: "󰏘",
            separator_before: false,
            subtabs: vec![
                SubTabDef {
                    key: "theme_appearance",
                    title: "Appearance",
                    icon: "󰏘",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 0,
                    child_count: 0,
                },
                SubTabDef {
                    key: "theme_wallpapers",
                    title: "Wallpapers",
                    icon: "󰸉",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 1,
                    child_count: 0,
                },
                SubTabDef {
                    key: "theme_apps",
                    title: "App theming",
                    icon: "󰏗",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 2,
                    child_count: 0,
                },
            ],
        },
        TabDef {
            key: "bar",
            title: "Bar",
            icon: "󰖲",
            separator_before: true,
            subtabs: vec![
                SubTabDef {
                    key: "bar_general",
                    title: "General",
                    icon: "󰍜",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 0,
                    child_count: 0,
                },
                SubTabDef {
                    key: "bar_modules",
                    title: "Modules",
                    icon: "󰐱",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 1,
                    child_count: 0,
                },
            ],
        },
        TabDef {
            key: "dock",
            title: "Dock",
            icon: "󰮯",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "launcher",
            title: "Launcher",
            icon: "󰵆",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "osd",
            title: "On-Screen Display",
            icon: "󰕾",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "notifications",
            title: "Notifications",
            icon: "󰂚",
            separator_before: false,
            subtabs: vec![
                SubTabDef {
                    key: "notifications_main",
                    title: "Notifications",
                    icon: "󰂚",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 0,
                    child_count: 0,
                },
                SubTabDef {
                    key: "notifications_styles",
                    title: "Styles",
                    icon: "󰏘",
                    group_parent: None,
                    is_group: false,
                    first_leaf: 1,
                    child_count: 0,
                },
            ],
        },
        TabDef {
            key: "screenshot",
            title: "Screenshot",
            icon: "󰹑",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "wellbeing",
            title: "Wellbeing",
            icon: "󰄉",
            separator_before: true,
            subtabs: vec![],
        },
        TabDef {
            key: "idle",
            title: "Idle",
            icon: "󰒲",
            separator_before: false,
            subtabs: vec![],
        },
        TabDef {
            key: "about",
            title: "About",
            icon: "󰋽",
            separator_before: true,
            subtabs: vec![],
        },
    ]
}

pub fn build_search_index(tabs: &[TabDef]) -> Vec<SearchEntry> {
    let mut out = Vec::new();
    let find_loc = |tab_key: &str, sub_key: Option<&str>| -> (usize, String, String, Option<(usize, String, String, String)>) {
        let ti = tabs.iter().position(|t| t.key == tab_key).unwrap_or(0);
        let t = &tabs[ti];
        let sub = sub_key.and_then(|sk| {
            t.subtabs
                .iter()
                .position(|s| s.key == sk)
                .map(|si| (si, t.subtabs[si].key.to_string(), t.subtabs[si].title.to_string(), t.subtabs[si].icon.to_string()))
        });
        (ti, t.title.to_string(), t.icon.to_string(), sub)
    };

    let mut add = |id: &str, title: &str, desc: &str, section: &str, tab_key: &str, sub_key: Option<&str>, icon: &str, kw: &str| {
        let (ti, tt, tic, sub) = find_loc(tab_key, sub_key);
        let (si, sk, st, sic) = match sub {
            Some((i, k, t, ic)) => (Some(i), Some(k), Some(t), Some(ic)),
            None => (None, None, None, None),
        };
        out.push(SearchEntry::new(
            id, title, desc, section, tab_key, tt, tic, ti, sk, st, sic, si, icon, kw,
        ));
    };

    // General -> Main
    add("general_avatar", "Profile picture", "Choose profile picture", "", "general", Some("general_main"), "󰀄", "avatar profile photo user image");
    add("general_language", "Language", "Interface language and localization", "", "general", Some("general_main"), "󰗊", "language locale i18n translation");
    add("general_mute_sfx", "Mute SFX", "Disable user interface sound effects", "", "general", Some("general_main"), "󰝟", "sound effects sfx audio mute silent");
    add("general_sfx_volume", "SFX volume", "Volume level for user interface sound effects", "", "general", Some("general_main"), "󰕾", "sound effects sfx audio volume loudness");
    add("general_quickactions", "Quickactions", "Enable floating quickactions overlay", "", "general", Some("general_main"), "󱓞", "quick actions calculator notes timer draw converter");
    add("general_auto_update", "Automatic updates", "Download updates in the background and install on restart", "", "general", Some("general_main"), "󰚰", "update automatic upgrade self update");
    add("network_bluetooth_pairing_agent", "Bluetooth pairing agent", "Show notifications to confirm Bluetooth pairing requests", "", "general", Some("general_main"), "󰂯", "bluetooth pairing passkey pin bluez");
    add("general_time_format", "Time format", "Format pattern (e.g. HH:mm:ss)", "", "general", Some("general_main"), "󰅐", "time format clock 12h 24h seconds");
    add("general_location", "Location", "Set coordinates for weather and sunrise/sunset gamma schedule", "", "general", Some("general_main"), "󰍎", "location latitude longitude city gps weather sunset");

    // General -> Weather
    add("weather_polling_interval", "Weather polling interval", "Polling frequency in minutes", "", "general", Some("general_weather"), "󰔛", "weather polling refresh minutes");
    add("weather_unit", "Weather unit", "Temperature scale for weather displays", "", "general", Some("general_weather"), "󰔏", "weather celsius fahrenheit kelvin metric imperial");
    add("weather_alerts_enabled", "Weather alerts", "Send notifications when the weather changes or warnings are issued", "", "general", Some("general_weather"), "󰖕", "weather alerts notifications warnings forecast");
    add("weather_quiet_hours", "Quiet hours", "Hold back non-urgent alerts during quiet period", "", "general", Some("general_weather"), "󰖔", "weather quiet hours sleep dnd schedule");

    // Display -> Display
    add("display_gamma", "Blue light filter", "Color temperature & day/night schedule via serpantinum-gamma", "", "display", Some("display_general"), "󰖔", "display night light blue light filter gamma redshift warm eye care serpantinum-gamma");
    add("display_gamma_schedule", "Day & night schedule", "Follow sun position or fallback hours automatically", "", "display", Some("display_general"), "󰥔", "display schedule sunset sunrise automatic gamma");
    add("display_gamma_temp", "Color temperature", "Adjust display warmth from 6500K to 2500K", "", "display", Some("display_general"), "󰔏", "color temperature kelvin warm night light gamma");
    add("display_uiscale", "UI Scale", "Fractional compositor scaling factor", "", "display", Some("display_general"), "󰍍", "display ui scale scaling hidpi dpi zoom monitor");
    add("display_widgets_hide_bar", "Hide bar in redactor", "Automatically hide the bar when editing desktop widgets", "", "display", Some("display_widgets"), "󰕰", "widgets redactor hide bar");
    add("lockscreen_edit", "Lock screen", "Customize the layout and backdrop of your lock screen", "", "display", Some("display_lockscreen"), "󰌾", "lockscreen lock screen redactor backdrop blur");

    // Audio (serpantinum-audio)
    add("audio_eq", "10-Band Equalizer", "PipeWire 10-band equalizer via serpantinum-audio", "", "audio", None, "󰓃", "equalizer eq serpantinum-audio pipewire bands bass treble vocal rock jazz");
    add("audio_dyneq", "Dynamic EQ", "Adaptive tonal balance listening to playback audio", "", "audio", None, "󰎈", "dynamic eq adaptive tonal balance serpantinum-audio");
    add("audio_balance", "Channel balance", "Stereo left/right output balance", "", "audio", None, "󰕾", "balance stereo left right audio");
    add("audio_mono", "Mono audio", "Mix stereo channels into mono output", "", "audio", None, "󰝟", "mono audio downmix channel");
    add("audio_swap", "Swap L/R", "Swap left and right audio channels", "", "audio", None, "󰓡", "swap left right channels audio");
    add("audio_dynamics", "Dynamic range", "Dynamic range compression modes (Off, Balanced, Night)", "", "audio", None, "󰒲", "dynamic range compression night balanced off");

    // Theme
    add("color_mode", "Color mode", "Switch shell and themed apps between light and dark", "", "theme", Some("theme_appearance"), "󰔎", "color mode dark light theme appearance");
    add("font", "Font family", "Choose shell UI font family", "", "theme", Some("theme_appearance"), "󰛖", "font typeface typography family");
    add("border_radius", "Border radius", "Corner rounding radius across the shell in pixels", "", "theme", Some("theme_appearance"), "󰞁", "border radius corner rounding px");
    add("element_opacity", "Element opacity", "Opacity of the bar, dock, widgets and shell elements", "", "theme", Some("theme_appearance"), "󰃟", "opacity transparency alpha bar dock");
    add("blur_background", "Blurred wallpaper background", "Blur or liquid glass effect behind translucent surfaces", "", "theme", Some("theme_appearance"), "󰂵", "blur liquid glass frosted wallpaper transparency");
    add("colors", "Theme presets", "Matugen wallpaper colors and built-in color palettes", "", "theme", Some("theme_appearance"), "󰏘", "colors theme presets palette matugen catppuccin nord dracula");
    add("theme_wallpapers", "Wallpaper directory", "Wallpaper folder, transition mode, and search provider", "", "theme", Some("theme_wallpapers"), "󰸉", "wallpaper directory carousel transition");
    add("app_theming", "App theming", "Applications recolored with the Serpantinum shell palette", "", "theme", Some("theme_apps"), "󰏗", "app theming gtk qt kitty cava");

    // Bar
    add("bar_position", "Bar position", "Select which screen edge the bar docks to", "", "bar", Some("bar_general"), "󱂬", "bar position top bottom left right");
    add("bar_width", "Bar width", "Percentage span of the bar along the screen edge", "", "bar", Some("bar_general"), "󰘖", "bar width length percentage");
    add("bar_thickness", "Bar thickness", "Change how thick the bar is", "", "bar", Some("bar_general"), "󰘖", "bar height thickness size");
    add("bar_style", "Bar style", "Modular, solid, or fill bar appearance", "", "bar", Some("bar_general"), "󰏘", "bar style modular solid fill distinct pills");
    add("bar_autohide", "Auto-hide bar", "Automatically hide the bar when not hovered", "", "bar", Some("bar_general"), "󰈉", "bar autohide timeout");
    add("bar_modules_layout", "Bar modules layout", "Arrange left, center, and right bar modules", "", "bar", Some("bar_modules"), "󰐱", "bar modules workspaces timedate weather media tray vol wifi bt");

    // Dock
    add("dock_enabled", "Enable dock", "Enable floating application dock", "", "dock", None, "󰅀", "dock enable taskbar launcher apps");
    add("dock_position", "Dock position", "Select screen edge to anchor the dock", "", "dock", None, "󰍹", "dock position bottom top left right");
    add("dock_element_size", "Element size", "Dimensions of individual app buttons in pixels", "", "dock", None, "󰘖", "dock icon size pixels");
    add("dock_hover_scale", "Hover scale effect", "Magnification level when hovering over dock items", "", "dock", None, "󰍔", "dock hover zoom magnification macos");
    add("dock_autohide", "Auto-hide dock", "Hide dock when not hovering over screen edge", "", "dock", None, "󰘓", "dock autohide intellihide");

    // Launcher
    add("launcher_position", "Screen position", "Select which screen edge the launcher attaches to", "", "launcher", None, "󰍹", "launcher position edge center");
    add("launcher_width", "Launcher width", "Total width of the launcher window in pixels", "", "launcher", None, "󰘖", "launcher width pixels");
    add("launcher_app_layout", "Apps layout", "Show apps as a list or as a grid of icons", "", "launcher", None, "󰕰", "launcher grid list apps layout");
    add("launcher_terminal_command", "Terminal command", "Command prefix used for > executions", "", "launcher", None, "󰆍", "launcher terminal kitty alacritty foot");

    // OSD
    add("osd_position", "OSD screen position", "Select preset position or drag on screen", "", "osd", None, "󰍹", "osd on-screen display position orientation horizontal vertical");
    add("osd_attach_bar", "Attach to bar", "Snap OSD popups to the status bar in solid or fill mode", "", "osd", None, "󱂬", "osd attach bar snap");
    add("osd_capslock", "Show on Caps Lock", "Show OSD indicator on Caps Lock toggle", "", "osd", None, "󰘲", "osd capslock numlock airplane keyboard layout");

    // Notifications
    add("notifications_dnd", "Do not disturb", "Suppress non-critical notification popups", "", "notifications", Some("notifications_main"), "󰂛", "notifications dnd do not disturb mute");
    add("notifications_position", "Popup position", "Choose where notification popups appear on screen", "", "notifications", Some("notifications_main"), "󰍹", "notifications popup position screen");
    add("notifications_timeouts", "Notification timeouts", "Configure low, normal, and critical popup timeouts", "", "notifications", Some("notifications_main"), "󰔛", "notifications timeout duration seconds");
    add("notifications_sound", "Notification sound", "Play audio cue when a notification arrives", "", "notifications", Some("notifications_main"), "󰕾", "notifications sound audio cue");
    add("notifications_styles", "Notification styles", "Classic, Material, and Christmas notification themes", "", "notifications", Some("notifications_styles"), "󰏘", "notifications styles classic material");

    // Screenshot, Wellbeing, Idle, About
    add("screenshot_capture_on_release", "Capture region on mouse release", "Take screenshot immediately on mouse release", "", "screenshot", None, "󰹑", "screenshot capture release region");
    add("screenshot_directory", "Screenshot directory", "Folder where screenshots are saved", "", "screenshot", None, "󰉋", "screenshot directory path folder");
    add("wellbeing_overview", "Digital wellbeing", "Screen time overview and per-app limits", "", "wellbeing", None, "󰄉", "wellbeing screen time usage limits");
    add("idle_enabled", "Enable Idle System", "Activate power management, dim, lock, DPMS, and suspend", "", "idle", None, "󰒲", "idle dim dpms lock suspend timeout caffeine");
    add("about_sysinfo", "System information", "Hardware, OS, kernel, shell, and Serpantinum version", "", "about", None, "󰋽", "about system hardware cpu gpu ram kernel version");

    out
}
