//! How `reshell.exe` itself is built: it starts on any PC, and takes no DLL from the folder it lies in.
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetErrorMode};

const PROGRAM: &str = env!("CARGO_BIN_EXE_reshell");

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_false_dll_beside_the_program_is_not_loaded() {
    let folder = Folder(std::env::temp_dir().join(format!("reshell-planted-{}", std::process::id())));
    fs::create_dir_all(&folder.0).unwrap();
    let copy = folder.0.join("reshell.exe");
    fs::copy(PROGRAM, &copy).unwrap();
    // All the names there are, because Windows' own DLLs need others: `d3d11.dll` once took a `dxgi.dll` from here.
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    let names = fs::read_dir(system).unwrap().map(|f| PathBuf::from(f.unwrap().file_name()));
    let dlls: Vec<PathBuf> =
        names.filter(|n| n.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll"))).collect();
    assert!(dlls.len() > 1000);
    for name in dlls {
        fs::write(folder.0.join(name), "Not a DLL. Whoever loads it cannot start.").unwrap();
    }
    // The copy inherits this. Without it Windows would show a message and wait, when the test fails.
    unsafe { SetErrorMode(SEM_FAILCRITICALERRORS) };
    let done = Command::new(&copy).arg("--help").output().unwrap();
    assert!(done.status.success(), "{}", done.status);
}

/// As when Explorer starts it out of a ZIP file.
#[test]
fn without_its_skins_it_says_what_to_do() {
    let folder = Folder(std::env::temp_dir().join(format!("reshell-alone-{}", std::process::id())));
    fs::create_dir_all(&folder.0).unwrap();
    let copy = folder.0.join("reshell.exe");
    fs::copy(PROGRAM, &copy).unwrap();
    let mut start = Command::new(&copy);
    let done = start.current_dir(&folder.0).env("RESHELL_HOME", folder.0.join("home")).output().unwrap();
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(!done.status.success() && said.contains("extract all of it first"), "{said}");
}

/// Nothing runs with a folder that has just been made, so nothing is told to do anything.
#[test]
fn a_command_ends_with_a_number_that_says_what_was_wrong() {
    let home = Folder(std::env::temp_dir().join(format!("reshell-do-{}", std::process::id())));
    let run = |args: &[&str]| Command::new(PROGRAM).args(args).env("RESHELL_HOME", &home.0).output().unwrap();
    let nobody = run(&["--do", "switch on dock"]);
    assert_eq!(nobody.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&nobody.stderr).contains("not running"));
    let wrong = run(&["--do", "start", "notepad"]);
    assert_eq!(wrong.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&wrong.stderr).contains("no command start"));
    let list = run(&["--list", "--json"]);
    let said = String::from_utf8_lossy(&list.stdout);
    assert!(list.status.success() && said.contains("\"running\": false"), "{said}");
}

/// These come with the Visual C++ runtime, which many PCs do not have.
#[test]
fn the_c_runtime_is_built_in() {
    let mut program = fs::read(PROGRAM).unwrap();
    program.make_ascii_lowercase();
    for name in ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"] {
        assert!(!program.windows(name.len()).any(|w| w == name.as_bytes()), "needs {name}");
    }
}
