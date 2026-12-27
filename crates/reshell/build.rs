//! Puts the icon and the name and version of the product into reshell.exe, where Windows looks for them.
const ICON: &str = "icon/reshell.ico";

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    // It gets the number 1, by which `tray.rs` finds it. The version comes from Cargo.toml.
    // Windows shows the description as the name of the program, for example in the Task Manager.
    winresource::WindowsResource::new()
        .set_icon(ICON)
        .set("ProductName", "Reshell")
        .set("FileDescription", "Reshell")
        .set("OriginalFilename", "reshell.exe")
        .compile()
}
