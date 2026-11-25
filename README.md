# Slate Screenwriting Studio

Slate is Playtime Studio's desktop screenwriting application. It is a native Rust program for Windows: it lays scripts out on industry-standard pages as you type, reads and writes Final Draft (`.fdx`) and Fountain files, and exports PDF.

## Install

**Download:** the current Windows setup is [`installers/Slate-Setup-1.3.0.exe`](installers/Slate-Setup-1.3.0.exe). On GitHub, open the file and choose **Download raw file**.

To rebuild it, the Windows setup is built on a Linux machine with `build/windows-setup.sh`. It needs Rust with the `x86_64-pc-windows-gnu` target, mingw-w64 and NSIS:

```sh
rustup target add x86_64-pc-windows-gnu
```

```sh
sudo apt-get install gcc-mingw-w64-x86-64 nsis
```

```sh
build/windows-setup.sh
```

The result is `release/Slate Setup <version>.exe`, a setup program that shows a welcome page and the license agreement, which must be accepted to install, then asks whether to install for everyone who uses the computer or only for the current user. Installing for everyone asks for administrator approval.

The setup is not code-signed, so Windows SmartScreen warns on first launch.

## Publish an update

Slate checks `https://huddle.playtime.studio/updates/slt-umrlzz831574jlrfktlzi4fv/latest.json` when it starts and every three hours. To publish a version:

1. Raise `version` in `Cargo.toml`, add its entry to `CHANGELOG.md`, build the setup with `build/windows-setup.sh` and copy it into `installers/` as `Slate-Setup-<version>.exe`.
2. On the PC that holds the update signing key (Forge3D's, in `%USERPROFILE%\.forge3d-release\update-signing-key.pem`), with this repository checked out and the studio share reachable, run:

```sh
node build/publish-update.cjs
```

It signs `latest.json` (the changelog entry becomes the update notes) and copies it and the setup to `\\truenas\huddle\updates\slt-umrlzz831574jlrfktlzi4fv`, keeping the three newest setups. Slate refuses an update that is not signed with that key or does not match its checksum. `SLATE_UPDATES_DIR` sends it to another folder.

## Run from source

Install [Rust](https://www.rust-lang.org/tools/install), then:

```sh
cargo run --release -p slate
```

A script can be opened from the command line by passing its path after `--`.

## Test

```sh
cargo test --workspace
```

The tests cover Final Draft and Fountain import and export, pagination against `crates/slate-core/tests/fixtures/long.golden.txt`, PDF export, and the editing rules. They also run live sessions between three writers over real connections with random edits, random editing with Mark changes on, random scripts through every file format, and the real window (`crates/slate-app/src/ui_tests.rs`). The live session tests use port 7448, so they fail while a copy of Slate is hosting on the same computer.

## Files

Scripts are saved as `.slate` files. Slate also opens `.fdx`, `.fountain`, and `.txt` files and exports Final Draft, Fountain, plain text, and PDF. It reopens the last draft when it starts; that draft and the settings are kept in the system's application data folder.

## Layout

- `crates/slate-core`: the script model, screenplay layout, pagination, file formats, and PDF export.
- `crates/slate-app`: the desktop application. `main.rs` is the app loop, `windows.rs` the dialogs, `ribbon.rs` and `panels.rs` the rest of the window, `live.rs` live sessions, `update.rs` updates.
- `crates/slate-app/help`: the guides shown in Slate Help (F1).
- `build/`: the Windows setup script (`installer.nsi`), the license agreement (`license.txt`), setup artwork, the update publisher (`publish-update.cjs`), and `third-party-notices.py`, which rewrites `THIRD-PARTY-NOTICES.txt` after dependencies change.

The bundled Courier Prime font carries its license in `crates/slate-app/assets/CourierPrime-LICENSE.txt`. The bundled English spelling dictionary (SCOWL, via Hunspell) carries its license in `crates/slate-app/assets/en_US-LICENSE.txt`.

`ROADMAP.md` lists what is planned. `docs/COLLABORATION.md` is the design for live collaboration.
