//! Puts the icon and the name and version of the product into reshell.exe, where Windows looks for them, and says where
//! Windows may look for its DLLs. `reshell.manifest` goes into every program of ours.
const ICON: &str = "icon/reshell.ico";
/// Of the window for folders. It has the number 2, for `explorer/entry.rs`.
const FILES: &str = "icon/files.ico";
/// Of a package of skins. It has the number 3, for `icons.rs` and `file_type.rs`.
const PACKAGE: &str = "icon/package.ico";

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    println!("cargo:rerun-if-changed={FILES}");
    println!("cargo:rerun-if-changed={PACKAGE}");
    // Only from System32 (0x800), or a false `dwmapi.dll` beside the program, for example in Downloads, would run inside it.
    // This is for the DLLs that the program is linked to. `main` does the same for those that are loaded later.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
        // The flag does not reach what those DLLs need themselves: `d3d11.dll` takes a `dxgi.dll` that lies beside the program.
        // So Direct3D is loaded when it is first used, which is after `main` has set the same rule for everything. The other
        // two are for the folders of other computers.
        for dll in ["d3d11", "netapi32", "mpr"] {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    println!("cargo:rerun-if-changed=reshell.manifest");
    let folder = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{folder}\\reshell.manifest");
    // It gets the number 1, by which `tray.rs` finds it. The version comes from Cargo.toml.
    // Windows shows the description as the name of the program, for example in the Task Manager.
    winresource::WindowsResource::new()
        .set_icon(ICON)
        .set_icon_with_id(FILES, "2")
        .set_icon_with_id(PACKAGE, "3")
        .set("ProductName", "Reshell")
        .set("FileDescription", "Reshell")
        .set("OriginalFilename", "reshell.exe")
        .compile()
}
