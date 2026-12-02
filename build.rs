//! Generates `$OUT_DIR/bundle.rs`: the list of third-party binaries
//! (yt-dlp, ffmpeg, ffprobe, qjs) fetched by `cargo xtask fetch-binaries`.
//!
//! Release builds embed them with `include_bytes!` (one self-contained file).
//! Debug builds only reference the files in `vendor/` so linking stays fast;
//! set `FITA_EMBED=1` to embed in debug builds too.

use std::{env, fmt::Write as _, fs, path::PathBuf};

fn main() {
    windows_icon();
    let target = env::var("TARGET").unwrap();
    let profile = env::var("PROFILE").unwrap();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let vendor = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("vendor")
        .join(&target);
    let bundle = vendor.join("bundle.tsv");

    println!("cargo:rerun-if-changed={}", bundle.display());
    println!("cargo:rerun-if-env-changed=FITA_EMBED");
    let embed = profile == "release" || env::var("FITA_EMBED").as_deref() == Ok("1");

    let mut code = String::from("&[\n");
    match fs::read_to_string(&bundle) {
        Ok(text) => {
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let cols: Vec<&str> = line.split('\t').collect();
                let [name, kind, payload, exe, sha256, version, ..] = cols[..] else {
                    panic!("malformed line in {}: {line:?}", bundle.display());
                };
                let path = vendor.join(payload);
                println!("cargo:rerun-if-changed={}", path.display());
                let kind = match kind {
                    "gz" => "Kind::Gzip",
                    "zip" => "Kind::Zip",
                    other => panic!("unknown kind {other:?} in {}", bundle.display()),
                };
                let data = if embed {
                    format!("Data::Embedded(include_bytes!({path:?}))")
                } else {
                    format!("Data::File({path:?})")
                };
                writeln!(
                    code,
                    "    Bundled {{ name: {name:?}, kind: {kind}, exe: {exe:?}, \
                     sha256: {sha256:?}, version: {version:?}, data: {data} }},"
                )
                .unwrap();
            }
        }
        Err(_) if profile == "release" => panic!(
            "\n\nNo bundled binaries for {target}. A release build must be standalone.\n\
             Run: cargo xtask fetch-binaries --target {target}\n\n"
        ),
        Err(_) => println!(
            "cargo:warning=No bundled binaries for {target} (run `cargo xtask fetch-binaries`). \
             Falling back to yt-dlp / ffmpeg / qjs found on PATH."
        ),
    }
    code.push(']');
    fs::write(out_dir.join("bundle.rs"), code).unwrap();
}

/// The `.exe` icon (Explorer, taskbar pins). Needs Windows' resource
/// compiler, so only when building on Windows for Windows.
fn windows_icon() {
    println!("cargo:rerun-if-changed=assets/icon/fita.ico");
    #[cfg(windows)]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon/fita.ico")
            .compile()
            .expect("embedding the Windows icon");
    }
}
