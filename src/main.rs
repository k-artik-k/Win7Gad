#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod assets;
mod config;
mod gadget_host;
mod gadgets;
mod services;
mod sidebar;
mod theme;
mod win32;

use std::path::PathBuf;
use std::process::ExitCode;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;

fn main() -> ExitCode {
    win32::dpi::init_per_monitor_v2_dpi();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    let args: Vec<String> = std::env::args().collect();
    let code = if let Some(pos) = args.iter().position(|a| a == "--verify-render") {
        let out_dir = args
            .get(pos + 1)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("verify_renders"));
        match app::verify_render_all(&out_dir) {
            Ok(n) => {
                println!("VERIFY_RENDER_OK count={} dir={}", n, out_dir.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("VERIFY_RENDER_ERR: {}", e);
                ExitCode::FAILURE
            }
        }
    } else {
        let _mutex = unsafe { CreateMutexW(None, false, w!("Local\\Win7SidebarRustSingleton")) };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            ExitCode::SUCCESS
        } else {
            app::AppState::run();
            ExitCode::SUCCESS
        }
    };

    win32::layered_window::shutdown_d2d();
    unsafe {
        CoUninitialize();
    }
    code
}
