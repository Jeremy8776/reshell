//! Reshell: a desktop for Windows 11 made of panels that skin files describe.
//!
//! It takes no keys and does not start with Windows. It leaves the taskbar alone unless it is told to hide
//! it; how it is given back whatever happens is in `docs/TASKBAR-RECOVERY.md`.
mod act;
mod app;
mod apps;
mod args;
mod clicks;
mod clipboard;
mod draw;
mod events;
mod hand;
mod icons;
mod load;
mod menu;
mod notice;
mod paint;
mod permit;
mod screens;
mod scripts;
mod settings;
mod show;
mod strip;
mod takeover;
mod tray;
mod typing;
mod uia;
mod view;
mod watch;
mod window;

use args::Todo;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::System::Console::SetConsoleCtrlHandler;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Owned};

/// Shown when the skin file is unusable from the start.
const BUILT_IN: &str = include_str!("../../../skins/starter/skin.toml");

fn main() -> ExitCode {
    let done = match args::parse(std::env::args().skip(1)) {
        Ok(Todo::Help) => {
            println!("{}", args::HELP);
            Ok(())
        }
        Ok(Todo::Guard) => takeover::guard(),
        Ok(Todo::Restore) => takeover::restore().map(|_| println!("The Windows taskbar is back.")),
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
    live.offer(watch::folder(&file), &reshell_script::check);
    let tried = match live.problems() {
        None => scripts::try_out(live.skin(), live.scripts()),
        Some(p) => Some(p.clone()),
    };
    match tried {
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
    println!("Showing {}\nShift and right-click a panel to quit, or press Ctrl+C here.", file.display());
    // Programs that a skin starts are not looked for in the folder Reshell was started from.
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let _ = home.map(std::env::set_current_dir);
    run(file, fallback).map_err(|e| format!("Reshell stopped: {e}"))
}

fn only_one() -> Result<Owned<HANDLE>, String> {
    // The guard of an earlier run may hold it for a moment while it gives the taskbar back.
    for _ in 0..20 {
        if let Some(one) = takeover::claim() {
            return Ok(one);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("Reshell is already running. Click its icon beside the clock to quit it first.".into())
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
    // Ctrl+C and closing the terminal quit in the same way as the menu.
    let _ = unsafe { SetConsoleCtrlHandler(Some(console_ends), true) };
    let mut app = app::App::new(file.clone(), fallback)?;
    // The first event is the content of the file; the panels appear with it.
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

extern "system" fn console_ends(_: u32) -> BOOL {
    events::post(events::Event::Quit);
    // Windows ends us when this returns, or after five seconds. The main thread is done well before.
    std::thread::sleep(Duration::from_secs(5));
    BOOL(1)
}
