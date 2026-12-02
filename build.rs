//! Standard builds require the matching ImGui static API shim.
//! Use the pinned shim in lib/ or select it with IMGUI_SMASH_LIB_DIR.
fn main() {
    println!("cargo:rerun-if-env-changed=IMGUI_SMASH_LIB_DIR");
    let directory = std::env::var_os("IMGUI_SMASH_LIB_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("lib"));
    let library = directory.join("libimgui_smash.a");
    println!("cargo:rerun-if-changed={}", library.display());
    assert!(library.is_file(), "Standard builds require the matching imgui-smash libimgui_smash.a; set IMGUI_SMASH_LIB_DIR. See docs/LEDGE_MENU.md");
    println!("cargo:rustc-link-search=native={}", directory.display());
    println!("cargo:rustc-link-lib=static=imgui_smash");
}
