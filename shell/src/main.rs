//! SH-ell: the bar and its popups.
//!
//! `sh-ell`                          runs the shell
//! `sh-ell skyline toggle`           opens or closes Skyline
//! `sh-ell wallpaper open|next`      opens the picker or picks at random
//! `sh-ell wallpaper set PATH`
//! `sh-ell ipc reload-config`        reads bar.json again

mod bar;
mod config;
mod draw;
mod icons;
mod ipc;
mod process;
mod skyline;
mod sources;
mod surface;
mod time;
mod wallpaper;
mod wm;

use std::process::ExitCode;

pub enum Msg {
    Command(String),
    Config,
    Wm(wm::State),
    Gpu(u64),
    Volume(Option<(u32, bool)>),
    Media(Option<(bool, String)>),
    Weather(Option<serde_json::Value>),
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = if args.is_empty() {
        surface::run()
    } else if ["skyline", "wallpaper", "ipc"].contains(&args[0].as_str()) {
        // tabs keep paths with spaces whole
        ipc::send(&args.join("\t")).map_err(|e| format!("the shell is not running: {e}"))
    } else {
        Err("usage: sh-ell [skyline toggle | wallpaper open|next|set PATH | ipc reload-config]".into())
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sh-ell: {e}");
            ExitCode::FAILURE
        }
    }
}
