/// Links the matching ImGui client shim only for overlay builds.
/// Beginner explanation: this small archive connects our window to the separate Switch renderer.
fn main() {
    println!("cargo:rerun-if-env-changed=IMGUI_SMASH_LIB_DIR");
    if std::env::var_os("CARGO_FEATURE_SWITCH_OVERLAY").is_none() {
        return;
    }
    let native_library_directory = std::env::var_os("IMGUI_SMASH_LIB_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("vendor"));
    let native_library_path = native_library_directory.join("libimgui_smash.a");
    println!("cargo:rerun-if-changed={}", native_library_path.display());
    assert!(
        native_library_path.is_file(),
        "Missing matching ImGui static shim; see docs/SETUP.md"
    );
    println!(
        "cargo:rustc-link-search=native={}",
        native_library_directory.display()
    );
    println!("cargo:rustc-link-lib=static=imgui_smash");
}
