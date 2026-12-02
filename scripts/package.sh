#!/usr/bin/env bash
# Packages a release build into dist/ for publishing.
#
#   scripts/package.sh <target-triple> <version>
#
# Expects target/<triple>/release/fita[.exe] (cargo build --release --target <triple>).
#   macOS   → fita-<ver>-macos-<arch>.zip    (Fita.app, ad-hoc signed)
#   Windows → fita-<ver>-windows-<arch>.exe
#   Linux   → fita-<ver>-linux-<arch>.tar.gz
set -euo pipefail

triple=$1
version=${2#v}
root=$(cd "$(dirname "$0")/.." && pwd)
bin_dir="$root/target/$triple/release"
dist="$root/dist"
mkdir -p "$dist"

case "$triple" in
  aarch64-apple-darwin)      name="fita-$version-macos-arm64" ;;
  x86_64-apple-darwin)       name="fita-$version-macos-x64" ;;
  x86_64-pc-windows-msvc)    name="fita-$version-windows-x64" ;;
  aarch64-pc-windows-msvc)   name="fita-$version-windows-arm64" ;;
  x86_64-unknown-linux-gnu)  name="fita-$version-linux-x64" ;;
  aarch64-unknown-linux-gnu) name="fita-$version-linux-arm64" ;;
  *) echo "unknown target: $triple" >&2; exit 1 ;;
esac

case "$triple" in
  *-apple-darwin)
    work=$(mktemp -d)
    app="$work/Fita.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "$bin_dir/fita" "$app/Contents/MacOS/fita"
    cp "$root/assets/icon/fita.icns" "$app/Contents/Resources/fita.icns"
    sed "s/@VERSION@/$version/g" "$root/packaging/macos/Info.plist" > "$app/Contents/Info.plist"
    # Not notarized yet; an ad-hoc signature still turns "the app is damaged"
    # into the normal "unidentified developer" prompt.
    codesign --force --deep --sign - "$app"
    out="$dist/$name.zip"
    rm -f "$out"
    ditto -c -k --keepParent "$app" "$out"
    rm -rf "$work"
    ;;
  *-windows-*)
    out="$dist/$name.exe"
    cp "$bin_dir/fita.exe" "$out"
    ;;
  *-linux-*)
    out="$dist/$name.tar.gz"
    tar -C "$bin_dir" -czf "$out" fita
    ;;
esac
echo "$out"
