# Slate Screenwriting Studio

Slate is Playtime Studio's desktop screenwriting application. It is a native Rust program for Windows, macOS, and Linux: it lays scripts out on industry-standard pages as you type, reads and writes Final Draft (`.fdx`) and Fountain files, and exports PDF.

## Install

**Download:** the current Windows setup is [`installers/Slate-Setup-1.0.0.exe`](installers/Slate-Setup-1.0.0.exe). On GitHub, open the file and choose **Download raw file**.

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

The result is `release/Slate Setup <version>.exe`. The **Build installers** workflow in the repository's **Actions** tab does the same on GitHub's machines for Windows, macOS and Linux, if Actions is available on the account.

- **Windows:** `Slate Setup <version>.exe`, a setup program that shows a welcome page and the license agreement, which must be accepted to install, then asks whether to install for everyone who uses the computer or only for the current user. Installing for everyone asks for administrator approval.
- **macOS and Linux:** the `slate` program file. Packaged installers for these systems are on the roadmap.

The builds are not code-signed, so Windows SmartScreen and macOS Gatekeeper warn on first launch.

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

The tests cover Final Draft and Fountain import and export, pagination against `crates/slate-core/tests/fixtures/long.golden.txt`, PDF export, and the editing rules.

## Files

Scripts are saved as `.slate` files. Slate also opens `.fdx`, `.fountain`, and `.txt` files and exports Final Draft, Fountain, plain text, and PDF. It reopens the last draft when it starts; that draft and the settings are kept in the system's application data folder.

## Layout

- `crates/slate-core`: the script model, screenplay layout, pagination, file formats, and PDF export.
- `crates/slate-app`: the desktop application.
- `build/`: the Windows setup script (`installer.nsi`), the license agreement (`license.txt`), and setup artwork.

The bundled Courier Prime font carries its license in `crates/slate-app/assets/CourierPrime-LICENSE.txt`. The bundled English spelling dictionary (SCOWL, via Hunspell) carries its license in `crates/slate-app/assets/en_US-LICENSE.txt`.

`ROADMAP.md` lists what is planned.
