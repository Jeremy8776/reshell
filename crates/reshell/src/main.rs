//! Reshell: a desktop for Windows 11 made of panels that skin files describe.
//!
//! It takes no keys, apart from a shortcut and the Windows key alone if the person wants that. It starts with
//! Windows only when that is switched on. It leaves the taskbar alone unless it is told to hide it; how it is given back whatever happens is in `docs/TASKBAR-RECOVERY.md`.
mod act;
mod also;
mod alt_tab;
mod answers;
mod app;
mod apps;
mod args;
mod asking;
mod attention;
mod band;
mod bar_pins;
mod bars;
mod base;
mod batteries;
mod blocks;
mod bonds;
mod carry;
mod changes;
mod clicks;
mod clipboard;
mod clips;
mod combo;
mod come_back;
mod command;
mod commanding;
mod controls;
mod crash;
mod crashes;
mod desk;
mod desktop;
mod dials;
mod draw;
mod edges;
mod events;
mod explorer;
mod file_icons;
mod file_type;
mod files;
mod flat;
mod fonts;
mod free;
mod front;
mod frost;
mod going;
mod grid;
mod guides;
mod hand;
mod handover;
mod helper;
mod helpers;
mod home;
mod icons;
mod items;
mod kept;
mod keys;
mod landing;
mod language;
mod layouts;
mod leave;
mod levels;
mod line;
mod listing;
mod load;
mod menu;
mod merged;
mod mirror;
mod mixer;
mod notice;
mod notifications;
mod obeying;
mod open_windows;
mod order;
mod own;
mod owners;
mod package;
mod paint;
mod passed_on;
mod permit;
mod pins;
mod preview;
mod programs;
mod question;
mod questions;
mod readings;
mod region;
mod registry;
mod remembered;
mod render;
mod room;
mod safe;
mod said;
mod screen_facts;
mod screens;
mod scripts;
mod sealed;
mod searches;
mod settings;
mod setup;
mod shortcut;
mod show;
mod sides;
mod sizing;
mod skins;
mod snap;
mod sources;
mod startup;
mod stepping;
mod store;
mod strip;
mod swap;
mod takeover;
mod terminal;
mod theme;
mod theme_wall;
mod through;
mod thumbs;
mod tiling;
mod tray;
mod tray_icons;
mod twins;
mod typing;
mod uia;
mod unread;
mod update;
mod use_file;
mod view;
mod wallpaper;
mod wanted;
mod watch;
mod web;
mod widgets;
mod window;
mod winkey;
mod words;
mod zoom;

use args::Todo;
use safe::{Safe, Why};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx};
use windows::Win32::System::Console::*;
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

/// Shown when no skin that is on can be used from the start.
const BUILT_IN: &str = include_str!("../../../skins/starter/skin.toml");

/// Explorer starts a program out of a ZIP file, but takes nothing along that lies beside it.
const NO_SKINS: &str = "Reshell does not find its folder \"skins\", which has to lie beside reshell.exe.\n\nIf you opened \
                        Reshell inside the ZIP file, extract all of it first. Then start reshell.exe from there.";

fn main() -> ExitCode {
    only_windows_dlls();
    // Before the current folder changes.
    home::folder();
    crash::watch();
    let done = match args::parse(std::env::args().skip(1)) {
        Ok(Todo::Help) => {
            println!("{}", args::HELP);
            Ok(())
        }
        Ok(Todo::ForFiles(job)) => helper::run(job),
        Ok(Todo::Guard) => takeover::guard(),
        Ok(Todo::GuardWaits) => takeover::guard_waits(),
        Ok(Todo::Ask) => asking::ask(),
        // Its number says what went wrong.
        Ok(Todo::Do(command)) => return commanding::run(&command),
        Ok(Todo::List { json }) => listing::run(json),
        Ok(Todo::Restore) => takeover::restore()
            .map(|_| println!("The Windows taskbar is back, and so are the icons on the desktop.")),
        Ok(Todo::Remove { everything }) => setup::remove(everything).map(|told| println!("{told}")),
        Ok(Todo::BeforeUpdate(folder)) => setup::before_update(&folder).map(|told| println!("{told}")),
        Ok(Todo::Check(file)) if package::is_package(Path::new(&file)) => check_package(Path::new(&file)),
        Ok(Todo::Check(file)) if words::is_language(Path::new(&file)) => {
            words::check(Path::new(&file)).map(terminal::say)
        }
        Ok(Todo::Pack { skin, to }) => args::find_folder(&skin).and_then(|from| pack(&from, to)),
        Ok(Todo::Base { skin, what }) => return ExitCode::from(base::run(&skin, &what)),
        Ok(Todo::Check(skin)) => args::find(&skin).and_then(check),
        Ok(Todo::Render { skin, to, open, theme, wallpaper, zoom }) => args::find(&skin).and_then(|file| {
            let theme =
                theme.map(|t| args::find_theme(&t, &file).and_then(|f| theme::colors_of(&f))).transpose()?;
            let _queue = ready().map_err(|e| e.to_string())?;
            let (theme, wall) = (theme.unwrap_or_default(), wallpaper.as_deref());
            for text in render::render(&file, &to, open, &theme, wall, zoom)? {
                terminal::say(format!("Does not fit: {text}"));
            }
            println!("{}", std::path::absolute(&to).unwrap_or(to).display());
            Ok(())
        }),
        Ok(Todo::SignIn) => sign_in(),
        Ok(Todo::Safe) => start_safe().inspect_err(|e| say(e)),
        Ok(Todo::Open(file)) => open(&file).inspect_err(|e| say(e)),
        Ok(Todo::Show { skins, panel }) => {
            let panel = panel || skins.is_empty() && first_start();
            which(&skins).and_then(|f| show(f, !skins.is_empty(), panel)).inspect_err(|e| say(e))
        }
        Err(e) => Err(format!("{e}\n\n{}", args::HELP)),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            terminal::complain(e);
            ExitCode::FAILURE
        }
    }
}

/// From now on DLLs that are asked for by name come from System32 only, not from the folder of the program or from `PATH`.
/// `build.rs` does the same for those that are there before `main`. Shell extensions still find what lies beside them.
fn only_windows_dlls() {
    // It is there since Windows 8. Without it the program works as before.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

fn check(file: PathBuf) -> Result<(), String> {
    let (live, wrong) = scripts::look(watch::folder(&file));
    match wrong {
        Some(p) => Err(format!("{}\n{p}", file.display())),
        None => {
            let name = &live.skin().name;
            terminal::say(format!("{}\nNo mistakes. The skin is called \"{name}\".", file.display()));
            live.left_out().iter().for_each(|l| terminal::say(format!("  {}", l.what)));
            let letters = fonts::Lettering::new(file);
            letters.missing(live.skin()).iter().for_each(|f| terminal::say(fonts::Lettering::lacks(f)));
            letters.bad().iter().for_each(|b| terminal::say(format!("{b}.")));
            let feeds = &live.skin().feeds;
            if !feeds.is_empty() {
                println!("It reads these, which was not done now:");
                feeds.iter().for_each(|f| terminal::say(format!("  {}", wanted::explained(f))));
            }
            Ok(())
        }
    }
}

fn check_package(file: &Path) -> Result<(), String> {
    let p = package::open(file)?;
    p.try_out()?;
    terminal::say(format!("{}\nNo mistakes. {}", file.display(), p.told()));
    Ok(())
}

fn pack(from: &Path, to: Option<PathBuf>) -> Result<(), String> {
    let about = package::said_by(from)?;
    if let Some(lack) = about.lacks() {
        let file = from.join(package::PACK);
        return Err(format!(
            "{lack} Say it in {}, such as:\n\nname = \"My skin\"\nauthor = \"Your name\"\nversion = \"1.0\"\nlicence = \"MIT\"",
            file.display()
        ));
    }
    let to = to.unwrap_or_else(|| package::file_name(&about).into());
    if !package::is_package(&to) {
        return Err(format!(
            "A package is called something.{}, and {} is not",
            package::ENDING,
            to.display()
        ));
    }
    let _queue = ready().map_err(|e| e.to_string())?;
    let made = package::make(from, &about, &to)?;
    made.left_out.iter().for_each(|f| terminal::say(format!("Left out, because no skin needs it: {f}")));
    let to = std::path::absolute(&to).unwrap_or(to);
    terminal::say(format!("{}\n{}", made.package.told(), to.display()));
    Ok(())
}

/// The skins that were named, or those that were on the last time, or the starter. None of them when all were
/// switched off.
fn which(named: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut all = named.iter().map(|n| args::find(n)).collect::<Result<Vec<_>, _>>()?;
    if named.is_empty() {
        // What is wrong with the settings is said when the program has started.
        let last = settings::Settings::read(&home::folder()).ok().and_then(|s| s.skins);
        let off = last.as_ref().is_some_and(Vec::is_empty);
        all = last.unwrap_or_default();
        all.retain(|f| f.is_file());
        if all.is_empty() && !off {
            all.push(
                args::find("starter")
                    .map_err(|e| if args::places().is_empty() { NO_SKINS.into() } else { e })?,
            );
        }
    }
    let mut been = vec![];
    all.retain(|f| {
        let plain = watch::plain(f);
        let new = !been.contains(&plain);
        been.push(plain);
        new
    });
    if all.len() > skins::MOST {
        return Err(skins::too_many());
    }
    Ok(all)
}

/// Nobody has switched a skin on or off yet, so nobody may know that there is a control panel.
fn first_start() -> bool {
    settings::Settings::read(&home::folder()).is_ok_and(|s| s.skins.is_none())
}

/// Nobody can read our text: started with a double click there is no terminal, or one that Windows has opened for us
/// alone and closes with us. Not when the text goes into a file or to another program.
fn unheard() -> bool {
    let Some(to) = unsafe { GetStdHandle(STD_ERROR_HANDLE) }.ok().filter(|h| !h.is_invalid()) else {
        return true;
    };
    let mut mode = CONSOLE_MODE::default();
    unsafe { GetConsoleMode(to, &mut mode).is_ok() && GetConsoleProcessList(&mut [0; 2]) == 1 }
}

fn say(problem: &str) {
    if unheard() {
        menu::tell(HWND::default(), problem)
    }
}

/// Show what is in this package, in the Reshell that runs already or in a new one. Windows does this on a double-click, see
/// `file_type.rs`.
fn open(file: &Path) -> Result<(), String> {
    let file = std::path::absolute(file).map_err(|e| e.to_string())?;
    if let Some(done) = passed_on::pass_on(&file) {
        return done;
    }
    // Explorer starts us in the folder of the package. Whoever has made what lies there has no say in which skins we find.
    if let Some(ours) = std::env::current_exe().ok().as_deref().and_then(Path::parent) {
        std::env::set_current_dir(ours).map_err(|e| e.to_string())?;
    }
    start(which(&[])?, First::Package(file), None)
}

/// What comes up at the start, beside the skins.
enum First {
    Nothing,
    Panel,
    Package(PathBuf),
}

/// `named`: the skins were asked for by name. `panel`: open the control panel.
fn show(files: Vec<PathBuf>, named: bool, panel: bool) -> Result<(), String> {
    if passed_on::ask_for_panel() {
        return if named {
            Err("Reshell is running already. Switch the skins on in its control panel, which is open now."
                .into())
        } else {
            println!("Reshell is running already. Its control panel is open now.");
            Ok(())
        };
    }
    // Without any skin there is nothing to be seen, so the control panel is the way in.
    let panel = panel || files.is_empty();
    start(files, if panel { First::Panel } else { First::Nothing }, None)
}

/// The person wants it without skins, because something does not work.
fn start_safe() -> Result<(), String> {
    if window::running() {
        return Err("Reshell is running already. Quit it first, with a right click on its icon beside the clock. Then start it \
                    with --safe again."
            .into());
    }
    start(which(&[])?, First::Panel, Some(Why::ByHand))
}

/// Windows has started us after signing in. Nobody looks at a terminal, and nobody has asked for the control panel.
fn sign_in() -> Result<(), String> {
    leave_console();
    if window::running() {
        return Ok(());
    }
    let done = which(&[]).and_then(|files| start(files, First::Nothing, None));
    done.inspect_err(|e| menu::tell(HWND::default(), e))
}

/// Windows before 11 24H2 does not know the setting in `reshell.manifest`, and has opened a window for our text.
fn leave_console() {
    unsafe {
        let _ = FreeConsole();
        for one in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let _ = SetStdHandle(one, HANDLE::default());
        }
    }
}

/// `safe`: come up without skins, for this reason.
fn start(mut files: Vec<PathBuf>, first: First, safe: Option<Why>) -> Result<(), String> {
    let _one = only_one()?;
    let safe = safe.or_else(|| crashes::due().then_some(Why::Crashes));
    crashes::begin();
    let safe = safe.map(|why| {
        crashes::forget();
        Safe::new(why, std::mem::take(&mut files))
    });
    let first = if safe.is_some() && matches!(first, First::Nothing) { First::Panel } else { first };
    startup::repair();
    file_type::repair();
    explorer::repair();
    let fallback = reshell_skin::parse(BUILT_IN).map_err(|e| format!("The built-in skin is broken: {e}"))?;
    files.iter().for_each(|f| println!("Showing {}", f.display()));
    println!("Click the icon beside the clock for the control panel, or press Ctrl+C here to quit.");
    // Programs that a skin starts are not looked for in the folder Reshell was started from.
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let _ = home.map(std::env::set_current_dir);
    let done = run(files, fallback, first, safe);
    // Everything of ours is gone, and the taskbar is back. A file that is just being copied is not left half done.
    changes::finish();
    setup::finish();
    done.map_err(|e| {
        crash::stopped(e.code().0);
        format!("Reshell stopped: {e}")
    })
}

fn only_one() -> Result<reshell_taskbar::Claim, String> {
    // The guard of an earlier run may hold it for a moment while it gives the taskbar back.
    for _ in 0..20 {
        if let Some(one) = takeover::claim() {
            return Ok(one);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("Reshell is already running, or an earlier one is just giving the Windows taskbar back. Quit it with its \
         icon beside the clock, or try again in a moment."
        .into())
}

/// Get this thread ready for the compositor, which needs a queue, and for COM. Screen readers reach us through it.
fn ready() -> windows::core::Result<DispatcherQueueController> {
    unsafe {
        // Each test has a thread of its own. When the last one with COM ends, Windows unloads what the crate `windows` still
        // remembers, and the next test falls over it. So COM stays, for as long as the tests run.
        #[cfg(test)]
        windows::Win32::System::Com::CoIncrementMTAUsage()?;
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        })
    }
}

fn run(
    files: Vec<PathBuf>,
    fallback: reshell_skin::Skin,
    first: First,
    safe: Option<Safe>,
) -> windows::core::Result<()> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)? };
    let _queue = ready()?;
    // For files that are carried with the mouse.
    unsafe { OleInitialize(None)? };
    let events = events::open();
    // Ctrl+C and closing the terminal quit in the same way as the menu.
    let _ = unsafe { SetConsoleCtrlHandler(Some(console_ends), true) };
    // The first events are the contents of the files; the panels appear with them.
    let mut app = app::App::new(files, fallback, safe)?;
    match first {
        First::Nothing => {}
        First::Panel => events::post(events::Event::Icon),
        First::Package(file) => events::post(events::Event::Package(file)),
    }
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let mut on = turn(&mut app, &events)?;
        if on && let Some(load) = app.lifting.take() {
            let mut last = Ok(true);
            let ours = app.control.0;
            carry::out::carry(&load, ours, &mut || {
                if let Ok(true) = last {
                    last = turn(&mut app, &events);
                }
            });
            // Whatever came with the end of it.
            on = last? && turn(&mut app, &events)?;
        }
        if !on {
            break;
        }
    }
    Ok(())
}

/// Answer everything that has happened, and bring the screens up to date. False: the program is to end.
fn turn(app: &mut app::App, events: &Receiver<events::Event>) -> windows::core::Result<bool> {
    while let Ok(e) = events.try_recv() {
        app.handle(e)?;
    }
    if app.quit() {
        // First, because somebody is waiting for that window.
        app.folders.end();
        app.save_edits(true);
        app.keep_values();
        app.put_windows_back();
        app.end_wallpaper();
        return Ok(false);
    }
    app.refresh()?;
    Ok(true)
}

extern "system" fn console_ends(_: u32) -> BOOL {
    events::post(events::Event::Quit);
    // Windows ends us when this returns, or after five seconds. The main thread is done well before.
    std::thread::sleep(Duration::from_secs(5));
    BOOL(1)
}
