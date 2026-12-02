//! Build helper tasks. Run with `cargo xtask <task>`.

mod manifest;

use std::{
    error::Error,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use flate2::{read::GzDecoder, write::GzEncoder};
use manifest::{Asset, Compression, Target, TARGETS};
use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const USAGE: &str = "\
Usage: cargo xtask <task>

Tasks:
  fetch-binaries [--target <triple>]... [--all]
      Download yt-dlp, ffmpeg, ffprobe and qjs for a target (default: host),
      verify their pinned SHA-256 and store them gzipped in vendor/<triple>/.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("fetch-binaries") => fetch_binaries(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn fetch_binaries(args: &[String]) -> Result<()> {
    let mut triples = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--target" => triples.push(it.next().ok_or("--target needs a value")?.clone()),
            "--all" => triples.extend(TARGETS.iter().map(|t| t.triple.to_string())),
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}").into()),
        }
    }
    if triples.is_empty() {
        triples.push(host_triple()?);
    }

    let vendor = workspace_root().join("vendor");
    for triple in &triples {
        let target = TARGETS.iter().find(|t| t.triple == triple).ok_or_else(|| {
            let known: Vec<_> = TARGETS.iter().map(|t| t.triple).collect();
            format!(
                "unsupported target `{triple}`; supported: {}",
                known.join(", ")
            )
        })?;
        println!("{triple}:");
        fetch_target(target, &vendor.join(triple))?;
    }
    Ok(())
}

/// Columns of `bundle.tsv`, read by the app's build.rs:
///
/// | column        | `gz` payload                     | `zip` payload                      |
/// |---------------|----------------------------------|------------------------------------|
/// | name          | yt-dlp / ffmpeg / ffprobe / qjs  | same                               |
/// | kind          | `gz`                             | `zip`                              |
/// | payload       | file in vendor/<triple>/         | same                               |
/// | exe           | executable file name             | executable path inside the folder  |
/// | sha256        | of the uncompressed executable   | of the zip file                    |
/// | version       | upstream version                 | same                               |
/// | source_sha256 | pinned hash from the manifest    | same                               |
fn fetch_target(target: &Target, dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let bundle_path = dir.join("bundle.tsv");
    let previous = fs::read_to_string(&bundle_path).unwrap_or_default();
    let mut lines = Vec::new();

    for (name, asset) in target.assets() {
        let (kind, payload) = match asset.compression {
            Compression::Zip => ("zip", format!("{name}.zip")),
            Compression::None | Compression::Gzip => ("gz", format!("{name}.gz")),
        };
        let payload_path = dir.join(&payload);

        let cached = previous.lines().find(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            cols.first() == Some(&name) && cols.get(6) == Some(&asset.sha256)
        });
        if let (Some(line), true) = (cached, payload_path.exists()) {
            println!("  {name:<8} {} (up to date)", asset.version);
            lines.push(line.to_string());
            continue;
        }

        println!("  {name:<8} {} downloading {}", asset.version, asset.url);
        let bytes = download_verified(asset)?;
        let tmp = payload_path.with_extension("tmp");
        let (exe, sha256) = match asset.compression {
            Compression::Zip => {
                let exe = exe_in_zip(&bytes)?;
                fs::write(&tmp, &bytes)?;
                (exe, asset.sha256.to_string())
            }
            Compression::Gzip => {
                let mut raw = Vec::new();
                GzDecoder::new(&bytes[..]).read_to_end(&mut raw)?;
                fs::write(&tmp, &bytes)?;
                (exe_name(name, target), sha256_hex(&raw))
            }
            Compression::None => {
                let mut enc = GzEncoder::new(fs::File::create(&tmp)?, flate2::Compression::best());
                enc.write_all(&bytes)?;
                enc.finish()?.sync_all()?;
                (exe_name(name, target), asset.sha256.to_string())
            }
        };
        fs::rename(&tmp, &payload_path)?;
        lines.push(format!(
            "{name}\t{kind}\t{payload}\t{exe}\t{sha256}\t{}\t{}",
            asset.version, asset.sha256
        ));
    }

    fs::write(&bundle_path, lines.join("\n") + "\n")?;
    println!("  wrote {}", bundle_path.display());
    Ok(())
}

fn exe_name(name: &str, target: &Target) -> String {
    if target.windows {
        format!("{name}.exe")
    } else {
        name.to_string()
    }
}

/// The executable of a PyInstaller onedir zip is the only file at its root
/// (everything else lives in `_internal/`).
fn exe_in_zip(bytes: &[u8]) -> Result<String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut root_files = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        if let Some(path) = entry.enclosed_name() {
            if entry.is_file() && path.components().count() == 1 {
                root_files.push(path.to_string_lossy().into_owned());
            }
        }
    }
    match root_files.as_slice() {
        [exe] => Ok(exe.clone()),
        other => Err(format!("expected one executable at the zip root, found {other:?}").into()),
    }
}

/// Downloads `asset` and checks it against its pinned SHA-256.
fn download_verified(asset: &Asset) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    ureq::get(asset.url)
        .call()?
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)?;

    let got = sha256_hex(&bytes);
    if got != asset.sha256 {
        return Err(format!(
            "checksum mismatch for {}\n  expected {}\n  got      {got}",
            asset.url, asset.sha256
        )
        .into());
    }
    Ok(bytes)
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn host_triple() -> Result<String> {
    let out = Command::new(std::env::var("RUSTC").unwrap_or_else(|_| "rustc".into()))
        .arg("-vV")
        .output()?;
    String::from_utf8(out.stdout)?
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .map(str::to_string)
        .ok_or_else(|| "could not determine host triple from `rustc -vV`".into())
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
        .to_path_buf()
}
