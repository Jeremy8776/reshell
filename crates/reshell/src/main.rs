//! Reshell: a skinnable bar that runs beside the Windows taskbar.
//!
//! It hides nothing, takes no keys, writes nothing to the registry and does not start with Windows.
//! Ending it in any way, even by force, leaves nothing to put back.
mod app;
mod apps;
mod args;
mod bar;
mod events;
mod icons;
mod load;
mod menu;
mod notice;
mod paint;
mod screens;
mod uia;
mod watch;
mod window;

use args::Todo;
use std::path::PathBuf;
use std::process::ExitCode;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Shown when the skin file is unusable from the start.
const BUILT_IN: &str = include_str!("../../../skins/starter/skin.toml");

fn main() -> ExitCode {
    let done = match args::parse(std::env::args().skip(1)) {
        Ok(Todo::Help) => {
            println!("{}", args::HELP);
            Ok(())
        }
        Ok(Todo::Check(skin)) => args::find(&skin).and_then(check),
        Ok(Todo::Show(skin)) => args::find(&skin).and_then(show),
        Err(e) => Err(format!("{e}\n\n{}", args::HELP)),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn check(file: PathBuf) -> Result<(), String> {
    let mut live = reshell_skin::LiveSkin::new(reshell_skin::parse("").map_err(|e| e.to_string())?);
    live.offer(watch::read(&file));
    match live.problems() {
        Some(p) => Err(format!("{}\n{p}", file.display())),
        None => {
            println!("{}\nNo mistakes. The skin is called \"{}\".", file.display(), live.skin().name);
            Ok(())
        }
    }
}

fn show(file: PathBuf) -> Result<(), String> {
    let _one = only_one()?;
    let fallback = reshell_skin::parse(BUILT_IN).map_err(|e| format!("The built-in skin is broken: {e}"))?;
    println!("Showing {}\nRight-click the bar to quit, or press Ctrl+C here.", file.display());
    run(file, fallback).map_err(|e| format!("Reshell stopped: {e}"))
}

/// Two copies would lie on top of each other. The name is free again when the program ends.
fn only_one() -> Result<windows::core::Owned<windows::Win32::Foundation::HANDLE>, String> {
    unsafe {
        let m = CreateMutexW(None, false, w!("Local\\Reshell.Bar")).map_err(|e| e.to_string())?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("Reshell is already running. Right-click its bar to quit it first.".into());
        }
        Ok(windows::core::Owned::new(m))
    }
}

fn run(file: PathBuf, fallback: reshell_skin::Skin) -> windows::core::Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    // Screen readers reach us through COM, on this thread.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()? };
    // The compositor needs this queue on its thread.
    let _queue: DispatcherQueueController = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })?
    };
    let events = events::open();
    let mut app = app::App::new(file.clone(), fallback)?;
    // The first event is the content of the file; the bar appears with it.
    if let Err(e) = watch::start(file) {
        eprintln!("Changes to the skin will not be noticed: {e}");
    }
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        while let Ok(e) = events.try_recv() {
            app.handle(e)?;
        }
        if app.quit() {
            break;
        }
        app.refresh()?;
    }
    Ok(())
}
