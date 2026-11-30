# Slate roadmap

## Where Slate stands

Slate is a native Rust desktop application (egui interface, no web technology). The goal is a tool that does what Final Draft does and produces the same industry-standard pages, in a window arranged the way screenwriters expect (ribbon, page on a grey field, status bar) but drawn in Slate's own style.

The earlier Electron app has been removed. It defined the behavior this roadmap ports; its last version is commit `617a486` in the repository history and can be consulted or run from there.

### Working today

| Area | What works | Where |
|---|---|---|
| Engine | Script model, layout table (10 characters and 6 lines per inch, 54 lines per US Letter page), pagination with (MORE)/(CONT'D), automatic (CONT'D), side-by-side dual dialogue | `crates/slate-core` |
| Formats | Final Draft and Fountain import and export, plain text and PDF export, `.slate` files | `crates/slate-core` |
| Editing | Pages in Courier Prime, caret and selection across paragraphs, Tab/Enter element flow, Ctrl+1..9, bold/italic/underline per paragraph, grouped undo and redo, clipboard | `crates/slate-app/src/editor.rs`, `view.rs` |
| Window | Tabbed ribbon, Navigator with scene lengths, project notes, status bar with zoom and fit width, light, dark and Match Windows (Match system on Linux) modes with accent colors, welcome window with recent scripts, title page, Slate Help guides, automatic updates | `crates/slate-app/src/main.rs` |
| Files | Native open and save dialogs, last draft reopened at launch | `crates/slate-app/src/files.rs` |
| Setup | Windows setup with license agreement; RPM for Fedora | `build/installer.nsi`, `build/slate.spec` |
| Together | Live sessions on the local network: host or join with an address and code, co-writers' carets, chat, watch-only guests | `crates/slate-core/src/sync.rs`, `crates/slate-app/src/live.rs` |

### Known gaps in what exists

- The Windows build has been through part of the checks in Step 1 of the plan below (updates, printing, spelling languages); the rest, including the file dialogs, live sessions on two PCs and read aloud voices, are still to do.

## Phases

Each phase ends with its features covered by tests in the crate that owns them and a run of the app.

### Phase 1: Windows check and polish (small)
- Done: icon on the program file (with version details), window and shortcuts; line icons in the ribbon and top row; clipboard buttons on the Home and Edit tabs.
- Done: final Slate logo in the Forge family style; splash screen shown for at least three seconds at launch; Windows setup matching Forge3D (welcome page, license agreement, all users or current user, upgrade detection); `build/windows-setup.sh` builds it on Linux and the current setup is committed in `installers/`; shortcuts take their icon from `Slate.exe` and the setup refreshes Windows' icon cache.
- The checks on a real Windows PC are tracked in Step 1 of the plan below.

### Phase 2: Typing aids (done)
- Suggestions while typing, built from the script: character names (the other speaker in an exchange first), extensions (V.O., O.S.), scene intros, locations, times of day, transitions. Tab or Enter accepts; Enter on a finished cue, time or transition also moves on.
- Element picker when Enter is pressed on an empty line; a letter or the arrows choose.
- Typing options (Format tab): automatic (CONT'D), saved with the script; brackets on new parentheticals, curly quotes and dashes from two hyphens, saved on the computer.

### Phase 3: Editing depth (done)
- Find and replace (Ctrl+F) with match case, whole words, previous/next, replace and replace all.
- Inline styling: bold, italic, underline, strikethrough and highlight on any part of a paragraph, stored per character; with no selection the buttons set the style of what is typed next. Round-trips through Final Draft (including strikeout and highlight) and Fountain (bold, italic, underline).
- Character manager: rename a character everywhere (cues, action and beats), highlight colors for cues, jump to the first speech.
- Spelling: English dictionary (SCOWL/Hunspell) bundled, misspellings underlined, suggestions and "add to this script's dictionary" on right-click, words in capitals skipped.
- Paragraph notes shown in the notes panel and marked in the page margin; alternate dialogue per line; custom elements with their own indent, width, alignment and capitals; insert symbol.
- Word movement and selection (Ctrl+arrows, double- and triple-click), Page Up/Down, Ctrl+Home/End.
- Input-method composition is wired in but untested; it needs checking with a Chinese or Japanese input method on a real machine.
- Known limit: in Fountain, two differently emphasized runs that touch (for example bold directly followed by italic) cannot be written unambiguously and may read back as plain text.

### Phase 4: Files and formats (done)
- `.slate` files open on double-click and Slate appears under "Open with" for `.fdx` and `.fountain` (registered by the Windows setup; Final Draft keeps `.fdx` if it is installed).
- A copy of the script is kept every five minutes while writing (40 kept); File > Versions restores one, and the restore can be undone.
- New scripts start from a template: screenplay, TV one-hour, TV half-hour, multicam sitcom, stage play. Page setup switches between US Letter and A4 and between screenplay, multicam and stage-play formats.
- PDF import (text PDFs; reads Slate's own PDFs back exactly, including speeches split across pages); RTF export.
- Print opens the Windows print dialog and prints the same pages as PDF export (since 1.4.0).
- Moved to phase 7, where the features themselves are built: Final Draft round trip of revisions, locked pages, notes and tags.
- Not covered: scanned (image-only) PDFs, which need text recognition.

### Phase 5: Views and writing modes (done)
- Focus mode (View tab or Ctrl+Shift+F) shows only the page; typewriter scrolling keeps the caret line in the middle of the window.
- Statistics: pages, scenes, words, speaking parts, dialogue per character, interior/exterior and day/night splits, scene lengths.
- Read aloud with Windows' own voice: current scene, from the caret, or the whole script. Each character can have their own voice, and a narrator voice reads the rest.
- Sprint timer in the status bar with words written, and a summary when it ends.
- Accessibility: the window exposes its controls to screen readers, and the page is announced as the screenplay text area. F6 moves between the page and the rest of the window, keyboard focus is outlined in the accent color, ribbon buttons are named for screen readers, and text and revision colors meet the WCAG AA contrast ratio in light and dark mode.
- System clipboard support was switched on, so copy and paste now work with other programs.
- Split view moves to phase 6, where the cards and outline it shows are built.

### Phase 6: Story tools (done)
- Beat board (View tab): beats in act columns, dragged between acts and reordered; each beat has a title, text, color, a linked scene and "leads to" connections drawn as arrows; archive and restore; acts can be renamed and added.
- Scene cards: one card per scene with color, page, length and summary; drag a card onto another to move the whole scene; double-click opens it in the script.
- Outline: every scene with editable heading and summary, its linked beats, and up/down moves.
- Story structure: a bar across the script's pages with scenes in their colors and beats at their linked scene, plus beats listed by act with their page.
- Split view shows the page beside any of these views.
- Scene cards print or export as PDF, three cards to a page.

### Phase 7: Production (done)
- Revision sets with the standard color sequence (white, blue, pink, yellow, green, goldenrod, buff, salmon, cherry, tan) and dates. With "Mark changes" on, edited paragraphs get a revision mark in the right margin in the set's color; marks can be cleared.
- Scene numbers in both margins; locking keeps them and gives new scenes letters (5A, 5B); omitted scenes print "OMITTED" under their number.
- Locked pages keep their numbers; new material flows onto A and B pages (12A, 12B).
- Tags on selected text in thirteen breakdown categories, a breakdown by scene, and scene, location, character and notes reports, each exportable as CSV.
- PDF and print options: page range, watermark, header and footer, title page on or off, revised pages in the revision color with the revision name in the header.
- Script compare lists paragraphs added, removed or changed since another file, with a jump to each.
- Final Draft round trip now includes revision sets and revised paragraphs.
- Revision marks cover only the changed words: the asterisk goes beside the lines that changed and revised text is shown in the revision color. Final Draft files carry the marks per text run, and revision colors are read from the file.
- Checked against a real Final Draft file (Version 4): elements, scene numbers and revision sets import correctly.
- Waiting on a Final Draft sample that contains a script note, a tagged item and locked pages: the round trip of paragraph notes, tags and locked pages. The first sample had none of these, so their layout in the file is still unconfirmed.
- Done: while Mark changes is on, deleted words and paragraphs stay on screen crossed out in the revision color (View > Deleted text hides them); printed pages and exports leave them out and keep the line's asterisk.

### Phase 8: Updates (done)
- Done: Slate checks a signed `latest.json` on the Huddle server at launch and every three hours, offers Update Now, Later and Skip This Version, checks the download's checksum and runs the setup on Install and Restart. `build/publish-update.cjs` signs and publishes a release.
- Done on a real machine (2026-11-25 to 2026-11-27): 1.2.0, 1.3.0, 1.3.1 and 1.4.0 published to Huddle from the studio PC, and an installed copy updated itself to 1.3.0, 1.3.1 and then 1.4.0 through Check for updates.
- Done in 1.5.0: Linux copies update from the same feed; `latest.json` carries the RPM under `linux` and Install and Restart installs it with `pkexec dnf`.
- macOS packages and code signing are not planned.

### Phase 9: Collaboration (large)
- Live shared sessions with presence and remote cursors, and chat.
- Done on the local network: File > Live session hosts or joins with an address and code; changes, carets, chat, Follow, watch-only guests, and guests who cannot save. Tested between two copies on one computer; still to test on two Windows PCs.
- Still to do: sessions through Huddle (`huddle.playtime.studio`), the server and sign-in Forge3D's Live Session already uses. The design is in `docs/COLLABORATION.md`: sessions through Huddle rooms and on the local network, browser sign-in handed to Slate (needs new Huddle endpoints, listed there), and guests who cannot save.

## Plan: what is needed or missing

Written after the 1.2.0 code review (2026-11-25) and updated for 1.5.0. Phases 2 to 8 and the local network half of Phase 9 are built; this is what stands between Slate and dependable daily use. Sizes: small is under a day of work, medium a few days, large a week or more.

### Step 1: Prove it on Windows (needs a Windows PC; nothing else can stand in for it)

Slate is built and tested on Linux. On Windows it has been installed, started and updated itself from Huddle to 1.4.0; the other checks below have not been reported back yet. This is now the most important step.

| Check | What to look for |
|---|---|
| Setup | Installs for one user and for everyone; shortcuts and `.slate` files open Slate. Upgrading in place already works; see Updates |
| First run | Splash, Open and Save dialogs, New and Open asking before unsaved work is dropped |
| Printing (done) | On 1.4.0 (2026-11-28), File > Print opened the Windows print dialog and printed through Microsoft Print to PDF: Courier Prime, the same line breaks, scene numbers, (MORE) and (CONT'D), page numbers and watermark position as the exported PDF |
| Read aloud | On 1.4.0 reading worked in the Windows default voice, but the voice lists offered nothing else; from 1.4.1 Slate reads the installed voices from the registry instead of PowerShell. Still to see: voices listed in Tools > Characters; each character read in their voice; curly quotes and accents read normally |
| Updates (done) | An installed copy offered 1.3.0, downloaded it, and Install and Restart finished on 1.3.0; the same copy then updated to 1.3.1 and moved to `Program Files\Playtime Studio\Slate`; the old folder was emptied but left behind, fixed in 1.4.0; it then updated to 1.4.0 |
| Live session | Two PCs, both on 1.3.0 or later (earlier versions can't join an encrypted session): firewall prompt, join with address and code, typing on both, chat, Guests can only watch, pulling the network cable for a few seconds, Leave, and the host pressing Leave with two guests in (the first guest takes over; allow the firewall prompt on that PC) |
| Spelling languages (done) | On 1.4.0 (2026-11-28), Tools > Language worked as described: French underlined "chateau", offered "château", and kept its choice after saving and opening |
| Typing in Chinese or Japanese | Text composed with the Windows input method lands in the page |
| Error log | Help > Error log folder opens, and `errors.log` records a failed update check |

Whatever this turns up is fixed before anything else in this plan.

### Step 1b: Prove it on Fedora 44 Workstation (needs the Fedora PC)

The 1.5.0 RPM was built on Linux, installed and removed with Fedora 44's rpm in a container, and the release binary started under X11 and kept its draft in `~/.local/share/Slate`. dnf could not reach Fedora's mirrors from there, so these are still to see on the real machine:

| Check | What to look for |
|---|---|
| Install | `sudo dnf install ./slate-1.5.1-1.x86_64.rpm` pulls in what it needs; Slate is in the app grid with its icon, opens under Wayland (1.5.0 closed with "Invalid min/max size"; fixed in 1.5.1), and shows its icon in the dash |
| Files | Double-clicking a `.slate` file opens Slate; `.fdx` and `.fountain` offer Slate under Open With; Open and Save dialogs appear |
| Read aloud | Voice lists show the base voices and the variants of the desktop's language; Stop stops at once |
| Print | File > Print opens the pages in the PDF viewer, and they print from there |
| Chinese and Japanese | Text from the input method shows in the page with the system's CJK font |
| Updates | With a 1.5.2 feed on Huddle, Install and Restart asks for the password, installs, and Slate opens again on 1.5.2 |
| Live session | A Windows PC and the Fedora PC join the same session |

### Steps 2 to 5: done in 1.3.0

- Live sessions: script settings merge item by item, sessions on the local network are encrypted, people who join late get the chat so far, and a disconnected guest sees how many changes are waiting.
- Production: accept and reject changes one at a time or all at once, review PDFs with deleted text crossed out, locked page breaks that follow deleted text on screen, and a personal dictionary for every script.
- Speed: the draft is kept from its own thread a second after a change, the planning views and status bar no longer redo the layout and word count every frame, and live sessions no longer copy the script on every keystroke.
- Code: `main.rs` is split into the app loop, `windows.rs`, `ribbon.rs` and `panels.rs`; `ui_tests.rs` drives the real window (typing, tabs, buttons, windows); there is an interface size setting, search in Help and a guide to every ribbon button.

### Done in 1.3.1

- Speed: typing lays out only the pages after the change and redraws only the pages that moved, about 1 ms per keystroke on a 200-page script.
- Code: each window is its own function, in `windows/app.rs`, `windows/writing.rs` and `windows/output.rs`; 19 tests drive the real window, covering every dialog that does not open a file picker.

### Done in 1.4.0

- Live sessions: when the host leaves, the guest who has been in longest takes over hosting and the others reconnect to them.
- Printing: File > Print opens the Windows print dialog and prints straight to the printer, with the same pages as PDF export.
- Spelling: English (UK), Spanish, French, German and Tagalog dictionaries, chosen per script on the Tools tab.
- Windows fixes found by reading the code: Chinese and Japanese shown with Windows' own fonts, watching guests kept read-only with an input method, speech text sent as UTF-8.

### Still open

| Item | Why | Size | Waiting on |
|---|---|---|---|
| Sessions through Huddle | Co-writers outside the office | large | Huddle needs the sign-in endpoints listed in `docs/COLLABORATION.md` |
| Final Draft script notes, tags and locked pages | They are dropped on import and export | medium | a sample `.fdx` from Final Draft that contains them |
| Run the tests on every push | GitHub Actions is unavailable, so the tests run only when a session or a person runs them | small | a machine to run them on |

### Not planned

- A macOS version, other Linux packages (Debian, Flatpak, AppImage) and code signing: Slate is for Windows and Fedora, and the setup and RPM stay unsigned for now, so SmartScreen warns on first run.
- Internet sharing by tunnel for live sessions: Huddle covers co-writers outside the office.

## Order and sizing

| Phase | Depends on | Size |
|---|---|---|
| 1 Windows check and polish (icons done) | none | small |
| 2 Typing aids (done) | none | small |
| 3 Editing depth (done) | 2 | medium |
| 4 Files and formats (done) | 3 | medium |
| 5 Views and writing modes (done) | none | small to medium |
| 6 Story tools (done) | none | medium to large |
| 7 Production (done) | 3, 4 | large |
| 8 Updates (done) | 1 | small |
| 9 Collaboration (local network done; Huddle to do) | 3, Huddle | large |

Phases 1 to 3 make the native app comfortable for daily writing. Phase 4 makes it safe to exchange scripts with Final Draft users. Phases 5 to 7 restore everything the earlier app offered, and 8 and 9 go beyond it.
