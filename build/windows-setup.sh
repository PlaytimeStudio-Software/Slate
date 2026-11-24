#!/bin/sh
# Builds release/Slate Setup <version>.exe on Linux.
# Needs: rustup target x86_64-pc-windows-gnu, mingw-w64 (gcc and windres), and NSIS (makensis).
set -e
cd "$(dirname "$0")/.."
cargo build --release -p slate --target x86_64-pc-windows-gnu
mkdir -p release
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
cd build
makensis -V2 "-DVERSION=$version" "-DEXE=../target/x86_64-pc-windows-gnu/release/slate.exe" installer.nsi
echo "Built release/Slate Setup $version.exe"
