//! Gathers llama.cpp's shared libraries and compute modules into one folder,
//! `<target>/<profile>/llama-libs`, which the app's installers ship and the
//! app loads at run time (Linux and Windows; Macs link llama.cpp in).

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=DEP_LLAMA_BACKENDS_DIR");
    let Ok(backends) = std::env::var("DEP_LLAMA_BACKENDS_DIR") else {
        return;
    };
    let backends = PathBuf::from(backends);
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let built = backends.parent().expect("llama.cpp's build folder");
    let libs = built.join(if windows { "bin" } else { "lib" });

    // OUT_DIR is <target>/<profile>/build/prepro-model-<hash>/out, or
    // <target>/<profile>/build/prepro-model/<hash>/out in Cargo's newer layout.
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let profile = out
        .ancestors()
        .find(|p| p.file_name().is_some_and(|n| n == "build"))
        .and_then(Path::parent)
        .expect("the target profile folder");
    let stage = profile.join("llama-libs");
    std::fs::create_dir_all(&stage).expect("make llama-libs");

    for (dir, keep) in [(&libs, true), (&backends, false)] {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let wanted = if windows {
                name.ends_with(".dll")
            } else if keep {
                // The names the libraries load each other by: libllama.so.0.
                name.matches('.').count() == 2 && name.contains(".so.")
            } else {
                name.ends_with(".so")
            };
            if !wanted || name.contains("common") {
                continue;
            }
            copy(&path, &stage.join(&name));
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    // llama-cpp-sys-2 hard-links its library links into the profile folders,
    // where they dangle, and its next rebuild fails on them: clear them.
    let folders = ["", "deps", "examples", "build", "build/deps"].map(|d| profile.join(d));
    for entry in folders
        .iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
    {
        let path = entry.path();
        if path.is_symlink() && !path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }
    println!("cargo:rustc-env=PREPRO_LLAMA_LIBS={}", stage.display());
    if !windows {
        // This crate's own tests and examples find the libraries here.
        println!(
            "cargo:rustc-link-arg=-Wl,--disable-new-dtags,-rpath,{}",
            stage.display()
        );
    }
}

/// Copies the file a link points at, replacing an older copy.
fn copy(from: &Path, to: &Path) {
    let from = std::fs::canonicalize(from).expect("resolve a library");
    let _ = std::fs::remove_file(to);
    std::fs::copy(&from, to).expect("copy a library");
}
