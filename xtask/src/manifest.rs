//! Pinned third-party binaries bundled into baixavideo, per target.
//!
//! Every asset is pinned to an exact release and SHA-256. The digests come from
//! the GitHub release API (`assets[].digest`). To upgrade, bump the release in
//! the macro below and replace every hash for that tool.

pub enum Compression {
    /// A single uncompressed executable.
    None,
    /// A single gzipped executable.
    Gzip,
    /// A folder (PyInstaller "onedir" build) with the executable at its root.
    Zip,
}

pub struct Asset {
    pub url: &'static str,
    /// SHA-256 of the downloaded file (before decompression).
    pub sha256: &'static str,
    pub compression: Compression,
    pub version: &'static str,
}

pub struct Target {
    pub triple: &'static str,
    pub windows: bool,
    pub yt_dlp: Asset,
    pub ffmpeg: Asset,
    pub ffprobe: Asset,
    pub qjs: Asset,
}

impl Target {
    /// (name, asset) pairs. The name is the executable's base name at runtime.
    pub fn assets(&self) -> [(&'static str, &Asset); 4] {
        [
            ("yt-dlp", &self.yt_dlp),
            ("ffmpeg", &self.ffmpeg),
            ("ffprobe", &self.ffprobe),
            ("qjs", &self.qjs),
        ]
    }
}

/// yt-dlp — https://github.com/yt-dlp/yt-dlp/releases
///
/// We use the zipped "onedir" builds, not the one-file executables: a one-file
/// build unpacks itself to a new temp folder on every run, which macOS (and
/// Windows Defender) re-scan each time — ~20 s per call vs ~0.3 s.
macro_rules! yt_dlp {
    ($file:literal, $sha:literal) => {
        Asset {
            url: concat!(
                "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/",
                $file
            ),
            sha256: $sha,
            compression: Compression::Zip,
            version: "2026.11.23",
        }
    };
}

/// Static ffmpeg/ffprobe builds — https://github.com/eugeneware/ffmpeg-static/releases
macro_rules! ffmpeg_static {
    ($file:literal, $sha:literal) => {
        Asset {
            url: concat!(
                "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/",
                $file
            ),
            sha256: $sha,
            compression: Compression::Gzip,
            version: "6.1.1",
        }
    };
}

/// QuickJS-NG (must be >= 0.12.0, older is very slow for yt-dlp) —
/// https://github.com/quickjs-ng/quickjs/releases
macro_rules! qjs {
    ($file:literal, $sha:literal) => {
        Asset {
            url: concat!(
                "https://github.com/quickjs-ng/quickjs/releases/download/v0.18.0/",
                $file
            ),
            sha256: $sha,
            compression: Compression::None,
            version: "0.18.0",
        }
    };
}

pub const TARGETS: &[Target] = &[
    Target {
        triple: "aarch64-apple-darwin",
        windows: false,
        yt_dlp: yt_dlp!(
            "yt-dlp_macos.zip",
            "43fc87fc581f64b48c366ce20b9cacb9c2949cc1ac4b9eca56fe25ac52dbb63b"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-darwin-arm64.gz",
            "8923876afa8db5585022d7860ec7e589af192f441c56793971276d450ed3bbfa"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-darwin-arm64.gz",
            "d986a8ec7b030899fe66a8a288ed809a3543338705a3ce178cfb85869c5d80be"
        ),
        qjs: qjs!(
            "qjs-darwin-arm64",
            "91fe89916d3b0a6c01c4dc8382a99c3c1fd91ecfc214aa81ca051902bcce590d"
        ),
    },
    Target {
        triple: "x86_64-apple-darwin",
        windows: false,
        yt_dlp: yt_dlp!(
            "yt-dlp_macos.zip",
            "43fc87fc581f64b48c366ce20b9cacb9c2949cc1ac4b9eca56fe25ac52dbb63b"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-darwin-x64.gz",
            "929b375c1182d956c51f7ac25e0b2b0411fb01f6f407aa15c9758efeb4242106"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-darwin-x64.gz",
            "d4da574d6e2e197bd259b47d69cf262df9e312af24ad960444f6d806d3d4c186"
        ),
        qjs: qjs!(
            "qjs-darwin-x86_64",
            "fa2c5dc78095daff566b32fab995ced12927875253b84216b91b834af2ef2b74"
        ),
    },
    Target {
        triple: "x86_64-pc-windows-msvc",
        windows: true,
        yt_dlp: yt_dlp!(
            "yt-dlp_win.zip",
            "824860984b96ca01de09f98f7bfd74ed7bbdce72a3340b51af8b9dc5ee037a5f"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-win32-x64.gz",
            "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-win32-x64.gz",
            "f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d"
        ),
        qjs: qjs!(
            "qjs-windows-x86_64.exe",
            "ff03398d74ea6e6bd3a8e58058f7003225abcac229d7d57775b7aaae812a49c7"
        ),
    },
    // No native arm64 ffmpeg/qjs builds: the x64 ones run under Windows' x64 emulation.
    Target {
        triple: "aarch64-pc-windows-msvc",
        windows: true,
        yt_dlp: yt_dlp!(
            "yt-dlp_win_arm64.zip",
            "289733d1c9be7b7be49f6eda99b1568a4a3bea3e56b047d2b9c57b8dc5eb66a4"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-win32-x64.gz",
            "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-win32-x64.gz",
            "f309e6223ad89d2fe54bccd420a7709b66fd27540674e92309578ed491a43c8d"
        ),
        qjs: qjs!(
            "qjs-windows-x86_64.exe",
            "ff03398d74ea6e6bd3a8e58058f7003225abcac229d7d57775b7aaae812a49c7"
        ),
    },
    Target {
        triple: "x86_64-unknown-linux-gnu",
        windows: false,
        yt_dlp: yt_dlp!(
            "yt-dlp_linux.zip",
            "cc4a3aa98fb438a1dac04a6fb006fe57acbeed00fc12db9ec84e3036dbbe6ccb"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-linux-x64.gz",
            "bfe8a8fc511530457b528c48d77b5737527b504a3797a9bc4866aeca69c2dffa"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-linux-x64.gz",
            "25d9b6ccb05e3d9de9e04e31e2506d8dd7f9f0418981965ac6df12e8d3afd067"
        ),
        qjs: qjs!(
            "qjs-linux-x86_64",
            "85ded23b9fabe8c1644fc40a8d2bbdd71157affcbd807359c618cc717ee24d7d"
        ),
    },
    Target {
        triple: "aarch64-unknown-linux-gnu",
        windows: false,
        yt_dlp: yt_dlp!(
            "yt-dlp_linux_aarch64.zip",
            "e80b05e7e7ae5e2b7ff480937b51699c733563bfa5c185a19dfceadc4e6191bf"
        ),
        ffmpeg: ffmpeg_static!(
            "ffmpeg-linux-arm64.gz",
            "754a678672298bc68156adff58aa7385a592c2b30b1d0ae8750c45c915c4bac0"
        ),
        ffprobe: ffmpeg_static!(
            "ffprobe-linux-arm64.gz",
            "2ab6aba60ee84412dff9188720703376cb4e7aaf7e0b5e43aa8249f2acae5bf8"
        ),
        qjs: qjs!(
            "qjs-linux-aarch64",
            "2c005c7171424a598d31c53c8dc4a0ae2e4958eb6fbb37908c885a307c78187c"
        ),
    },
];
