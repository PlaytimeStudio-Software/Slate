#!/bin/sh
# Builds release/slate-<version>-1.x86_64.rpm for Fedora on Linux.
# Needs: rpmbuild (the rpm package on Fedora, Debian and Ubuntu).
set -e
cd "$(dirname "$0")/.."
cargo build --release -p slate
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
top="$(pwd)/target/rpmbuild"
rm -rf "$top"
rpmbuild -bb --quiet --define "_topdir $top" --define "slate_version $version" --define "slate_root $(pwd)" build/slate.spec
mkdir -p release
cp "$top/RPMS/x86_64/slate-$version-1.x86_64.rpm" release/
echo "Built release/slate-$version-1.x86_64.rpm"
