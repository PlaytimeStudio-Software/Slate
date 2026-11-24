# Slate Screenwriting Studio

Slate is a desktop screenplay editor with a beat board, scene navigation, revision tracking, production reports, and FDX, Fountain, and PDF tools. It installs on Windows, macOS, and Linux.

## Native app (Rust)

Slate is being rewritten as a fully native Rust application with no web technology. The workspace is in `crates/`:

- `crates/slate-core`: the script model, screenplay layout, pagination, Fountain and Final Draft import and export, and PDF export.
- `crates/slate-app`: the desktop application.

Install Rust, then:

```sh
cargo run --release -p slate
```

```sh
cargo test --workspace
```

The **Build native app** workflow builds it for Windows, macOS, and Linux. On Windows it also produces a setup program with the license agreement from `build/native.nsi`.

Scripts are saved as `.slate` files and the app reopens the last draft when it starts. `ROADMAP.md` lists what the native app does today and what is still to be ported.

The sections below describe the earlier Electron app, which stays in the repository until the native app covers the same features.

## Legacy app: install

Installers are built by the **Build installers** workflow. In the repository's **Actions** tab, open that workflow, select **Run workflow**, and download the artifact for your system when it finishes: an `.exe` setup for Windows, a `.dmg` for macOS, or an `.AppImage` for Linux. Pushing a tag that starts with `v` runs the same build.

The Windows setup shows a welcome page and the license agreement in `build/license.txt`, which must be accepted to install. Its wording and artwork are in `build/installer.nsh`, `build/installerSidebar.bmp`, and `build/installerHeader.bmp`.

The installers are not code-signed, so Windows SmartScreen and macOS Gatekeeper warn on first launch.

## Legacy app: run from source

Install Node.js 24 or newer, then:

```sh
npm install
```

```sh
npm start
```

To build an installer for the system you are on, run `npm run installer`. The result is written to `release/`.

Drafts are stored in the app's own data on your computer.

## Legacy app: test

```sh
npm test
```

The tests cover FDX and Fountain import and export and compare pagination against `tests/fixtures/long.golden.txt`. After an intended layout change, run `UPDATE_GOLDEN=1 npm test` and review the diff of that file.

## Collaboration server

Live collaboration is unavailable in the desktop app until it is connected to a hosted server. The server source is in `worker/`. `npm run build` bundles it into `dist/server/index.js`, an ES module Worker that needs a Cloudflare D1 database bound as `DB` with the SQL in `drizzle/0000_shared_drafts.sql` applied. [Cloudflare D1 setup](https://developers.cloudflare.com/d1/get-started/) The Worker must be wired to the host's verified identity and access checks before collaboration is enabled.

## Layout

The interface is in `dist/`, the desktop shell in `desktop/`, installer resources in `build/`, and tests in `tests/`. The bundled PDF.js files carry their license in `dist/vendor/pdfjs-LICENSE.txt`. The bundled Courier Prime font carries its license in `dist/vendor/fonts/courier-prime-LICENSE.txt`.
