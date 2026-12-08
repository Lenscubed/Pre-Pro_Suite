fn main() {
    // llama.cpp's Metal code checks the macOS version at run time
    // (`@available`), which needs clang's runtime library. Rust doesn't link
    // it on its own, so a build for older Macs (macOS 11, as the bundle
    // targets) fails with "___isPlatformVersionAtLeast" missing.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && let Ok(out) = std::process::Command::new("clang")
            .arg("--print-resource-dir")
            .output()
    {
        let dir = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        if !dir.is_empty() {
            println!("cargo:rustc-link-search=native={dir}/lib/darwin");
            println!("cargo:rustc-link-lib=static=clang_rt.osx");
        }
    }
    // On Linux, llama.cpp's shared libraries sit in a folder the program
    // finds relative to itself: next to it in a build, and in the
    // installer's resource folder (/usr/lib/Pre-Pro Suite/llama-libs) once
    // installed, also inside an AppImage or Flatpak. RPATH (not RUNPATH) so
    // the libraries find each other there too.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!(
            "cargo:rustc-link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/llama-libs:$ORIGIN/../llama-libs:$ORIGIN/../lib/Pre-Pro Suite/llama-libs"
        );
    }
    // The installers ship this folder; scripts/stage-llama-libs.mjs fills
    // it just before bundling. It must exist (even empty) for every build.
    let _ = std::fs::create_dir_all("llama-libs");
    tauri_build::build()
}
