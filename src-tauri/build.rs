use std::env;
use std::path::PathBuf;

fn main() {
    let windows_msvc = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !windows_msvc {
        tauri_build::build();
        place_resources();
        return;
    }

    // Tauri's menus (muda) and the dialog plugin (rfd) import TaskDialogIndirect, which only
    // Common Controls v6 exports, and an executable gets v6 only through its application
    // manifest. tauri-build links its manifest into the binaries alone
    // (`rustc-link-arg-bins`), so the lib's unit-test executable had none and the loader
    // refused to start it (STATUS_ENTRYPOINT_NOT_FOUND). `rustc-link-arg-tests` would not
    // reach it either: it applies to tests/*.rs only. So the linker embeds the manifest
    // into everything this package links (the app, the unit-test executables, the cdylib),
    // and tauri-build leaves it out of its resource file, so that the app carries it once.
    // The file is tauri-build's default manifest plus the `longPathAware` setting
    // (M8); it says there what that is for and what the user's machine still needs.
    let manifest =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("windows-app-manifest.xml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
    // No UAC section: the manifest stays what tauri-build embedded before.
    println!("cargo:rustc-link-arg=/MANIFESTUAC:NO");

    let windows = tauri_build::WindowsAttributes::new_without_app_manifest();
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows))
        .expect("failed to run tauri-build");
    place_resources();
}

/// Puts the bundled scripts next to the executable, where `resource_dir()` looks for them
/// in a development run (`tauri dev`, `cargo run`).
///
/// tauri-build copies the resources itself, to the folder three levels above `OUT_DIR`.
/// That was `target/<profile>` while Cargo wrote `build/<package>-<hash>/out`; a newer
/// Cargo writes `build/<package>/<hash>/out`, so the copy lands in `target/<profile>/build`
/// and the app started from the target folder lists no bundled script. The profile folder
/// is found here by name instead: the parent of the `build` folder above `OUT_DIR`. An
/// installed app is not affected, the bundler takes the resources from the source.
fn place_resources() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let Some(profile_dir) = out_dir
        .ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "build"))
        .and_then(|build| build.parent())
    else {
        return;
    };
    // Where tauri-build put them; the same folder with the older layout, nothing to do then.
    if out_dir.ancestors().nth(3) == Some(profile_dir) {
        return;
    }
    let source = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("resources/scripts");
    let target = profile_dir.join("scripts");
    let entries = std::fs::read_dir(&source).expect("resources/scripts is readable");
    std::fs::create_dir_all(&target).expect("the scripts folder can be created");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            std::fs::copy(&path, target.join(entry.file_name()))
                .expect("a bundled script can be copied");
        }
    }
}
