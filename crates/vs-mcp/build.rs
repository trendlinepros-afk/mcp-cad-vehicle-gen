//! Links the Visual C++ runtime into `vehicle-studio-mcp.exe` (like Tauri
//! does for the app), so Claude or ChatGPT can start it on a PC without the
//! Visual C++ redistributable. Does nothing on other systems.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    static_vcruntime::metabuild();
}
