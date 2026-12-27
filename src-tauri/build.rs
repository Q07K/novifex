use std::path::Path;

fn main() {
    let screens = Path::new("../dist");
    println!("cargo:rerun-if-changed=../dist");
    if !screens.join("index.html").exists() {
        // Tests and lints need no screens, only a folder to look into. The app without them would be an empty window.
        let is_release = std::env::var("PROFILE").is_ok_and(|profile| profile == "release");
        assert!(
            !is_release,
            "There are no screens in dist. Use: npm run build"
        );
        std::fs::create_dir_all(screens).expect("a folder for the screens");
    }
    println!("cargo:rerun-if-changed=windows.manifest");
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows.manifest"));
    let about = tauri_build::Attributes::new().windows_attributes(windows);
    tauri_build::try_build(about).expect("the resources of the app")
}
