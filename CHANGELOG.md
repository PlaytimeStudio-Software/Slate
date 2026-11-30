# Changelog

All notable changes to Slate are recorded here.

## 1.5.1 — 2026-11-30

### Fixed

- On Linux under Wayland (Fedora's default desktop), Slate closed with "Invalid min/max size" as the splash screen gave way to the main window. The splash screen's fixed size stayed behind as the window's largest size, smaller than the main window's smallest; it is now cleared first.

## 1.5.0 — 2026-11-30

### Added

- Slate for Linux, packaged as an RPM for Fedora (`installers/slate-1.5.0-1.x86_64.rpm`). It installs with `sudo dnf install ./slate-1.5.0-1.x86_64.rpm`, appears in the app grid, opens `.slate` files and offers itself for `.fdx` and `.fountain`.
- On Linux, settings, the last draft, versions and the error log are kept in `~/.local/share/Slate`; Read aloud speaks through Speech Dispatcher; File > Print opens the pages in the PDF viewer to print from there; Chinese and Japanese are shown with the fonts fontconfig picks.
- Linux copies update themselves from Huddle like Windows ones: `latest.json` carries the RPM under `linux`, signed the same way, and Install and Restart asks for the password, installs it with dnf and opens Slate again.

### Changed

- The voice lists say "Default voice" instead of "Windows default".

## 1.4.2 — 2026-11-29

### Changed

- The splash screen matches the other Playtime Studio apps: the swoosh above "Playtime Studio" is the loading bar, filling from left to right as Slate starts, and the version is centered underneath. The bar and status text along the bottom are gone.

## 1.4.1 — 2026-11-28

### Fixed

- The voice lists in Read aloud and Tools > Characters show the voices installed in Windows again. Slate now reads them straight from Windows instead of asking PowerShell, which could come back empty and left only "Windows default".

### Changed

- The watermark on PDFs and printed pages runs corner to corner through the middle of the page, sized to its length: up to 144 points for a short word like DRAFT, smaller for longer ones so it always fits. Before, it sat small in the lower left.

## 1.4.0 — 2026-11-27

### New

- Spelling in English (UK), Spanish, French, German and Tagalog as well as English (US). Tools > Language chooses the dictionary, and the choice is saved with the script.
- File > Print opens the Windows print dialog and prints straight to the printer, with the same pages as PDF export. It no longer goes through a PDF viewer.
- When the host leaves a live session, the guest who has been in it longest takes over hosting, and everyone else reconnects to them without losing changes they hadn't sent yet. The session still ends for everyone when guests can only watch or the host is alone.

### Fixed

- Chinese and Japanese typed with a Windows input method now show on the page and in every window, using the Microsoft YaHei and Yu Gothic fonts that come with Windows. Before, they showed as empty boxes.
- A guest who can only watch can no longer type into the script through an input method.
- Read aloud passes curly quotes, dashes and accented letters to Windows speech correctly instead of as garbled characters.
- Updating from a copy in the old install folder now removes that folder. In 1.3.1 it emptied the folder but left it behind, because the setup was still working inside it.

## 1.3.1 — 2026-11-27

### Changed

- Slate now installs into the Playtime Studio folder: `C:\Program Files\Playtime Studio\Slate`, or `%LOCALAPPDATA%\Programs\Playtime Studio\Slate` when installed only for you. A copy in the old folder moves there when it updates. A folder you chose yourself stays where it is.

### Faster

- Typing on a long script lays out only the pages after the change and redraws only the pages that moved: about 1 ms per keystroke on a 200-page script, down from about 4.4 ms.

### Fixed

- Insert > Symbol no longer offers ♪ and ♥, which the script font cannot show and a PDF cannot print. The dagger (‡) now shows on the page instead of a box.
- Screen readers now read the name of each field in Find and replace, Title page and PDF export.

### Under the hood

- Each window is its own function, in three files, instead of one 1,100-line function.
- Nineteen tests now drive the real window, up from six. They cover PDF export, Print, Title page, Page setup, Find and replace, Characters, Statistics, Reports, Revision sets, Typing options, Symbols, Custom elements, Versions, and the unsaved-changes prompt.

## 1.3.0 — 2026-11-25

### New

- Accept or reject marked changes one at a time (right-click a change), or all at once with Accept all and Reject all on the Production tab.
- PDF export and Print can include deleted text, crossed out, for a marked-up review copy.
- Live sessions are encrypted. The session code unlocks them and is never sent over the network.
- Live sessions keep both writers' changes when they edit different notes, beats, tags, character colors or settings at the same moment.
- People who join a live session late see the chat so far, and a disconnected guest sees how many of their changes are waiting.
- A personal dictionary: add a word once and every script accepts it.
- View > Appearance has an interface size, from 90% to 150%.
- Slate Help has a search box and a guide to every ribbon button.

### Faster

- The draft is kept a second after you stop typing, from a separate thread, and can no longer be left half-written by a crash.
- The planning views and the status bar no longer redo the page layout and the word count many times a second.
- Live sessions no longer copy the whole script on every keystroke.

### Fixed

Found by a review of the code with randomized tests (three writers editing at once, 10,000 random edits with Mark changes on, and 200 random scripts through every file format), and by new tests that drive the real window.

- Live session: the host stopped taking in changes after about 128 messages in some conditions, and answered each message up to a tenth of a second late. It now accepts connections as they arrive.
- Live session: a guest whose edit landed in a paragraph someone had just deleted fell out of step with the host for the rest of the session. The host now answers every change.
- Live session: a guest's unsent changes are dropped cleanly when the host switches to "Guests can only watch", instead of leaving the guest out of step.
- Live session: adding a beat or locking pages during a session could give a new paragraph or beat a number another writer was about to use. Everyone's new numbers now come from their own range, and a script hosted a great many times is renumbered when hosting starts.
- Live session: guests could still export report CSVs and export or print scene cards; these are now turned off for guests like the other exports.
- Live session: Start hosting is turned off while a join is in progress; someone who joins sees everyone's caret at once; names are limited to 40 characters and chat messages to 2,000; the host shows every address of the computer, including on a network with no internet.
- Clicking on the "(CONT'D)" beside a character name could put the caret past the end of the name.
- With Mark changes on, joining or splitting paragraphs could leave crossed-out text recorded past the end of its paragraph; a deleted paragraph was sometimes not shown as deleted when its text also appeared inside a neighbor.
- Updates: an update source that is a folder with a dot in its name (such as `updates.v2`) looked for the setup in the wrong folder.
- The Third-Party Notices window stretched wider than the screen because of one very long line; long lines now scroll sideways.
- Locked page breaks sat slightly off on screen while deleted text was shown.

## 1.2.0 — 2026-11-25

- Live session on the local network (File > Live session): one writer hosts and others join with the address and an eight-digit code. Everyone's changes appear on every computer, co-writers' carets show in their color with their name, the Navigator shows who is in which scene, Follow keeps your view on someone, and a Chat tab sits beside Script notes. Undo is your own. Guests cannot save, export or print, and their own script comes back when they leave. The host can make guests watch only.
- While Mark changes is on, deleted words and paragraphs stay on screen crossed out in the revision color, and View > Deleted text hides them. Printed pages and exports leave them out, and lines that only lost words still get their revision asterisk. Clear marks removes them.
- Revision marks no longer color the character beside a deletion.
- Accessibility: F6 moves between the page and the rest of the window, and the button that has keyboard focus is outlined in the accent color. Screen readers name every ribbon button. Faded text, the Teal accent and revision colors on screen meet the WCAG AA contrast ratio in light and dark mode.
- Read aloud can give each character their own Windows voice (Tools > Characters), and a Narrator voice reads everything else. Text in other languages and accents is passed to Windows speech correctly, and no console window opens while it reads.

## 1.1.0 — 2026-11-25

- Automatic updates: Slate checks for a new version when it starts and every three hours, and shows a message with Update Now, Later and Skip This Version. Updates are downloaded, checked against their signature and checksum, and installed with Install and Restart. Help > Check for updates checks by hand and sets the update source.
- Slate Help (F1) with guides on writing, editing, planning, files, production, appearance, updates and troubleshooting.
- The Help tab has Slate Help, Shortcuts, Welcome, Check for updates, Error log folder and About Slate.
- About Slate shows the version, the License Agreement and the Third-Party Notices.
- Errors, crashes and failed updates are written to `%APPDATA%\Slate\logs\errors.log`.
- View > Appearance chooses Light, Dark or Match Windows, and an accent color: Slate Blue, Teal, Amber, Rose or Graphite.
- Windows have a cleaner look: rounded corners, a soft shadow, the title on the left with a close button, and the main action in the accent color.
- The splash screen no longer says "Internal use only".

## 1.0.1 — 2026-11-25

Slate is now for Windows only.

- Shortcuts use Ctrl alone, and the shortcut list no longer mentions Cmd or Option. Alt+Left and Alt+Right no longer move by word; Ctrl+Left and Ctrl+Right still do.
- If Windows speech cannot start, read aloud says "Windows speech could not be started."

## 1.0.0 — 2026-11-24

First release of Slate as a native desktop application, written in Rust, for Windows.

### Install and launch

- Windows setup with a welcome page, the license agreement (which must be accepted), and a choice between installing for everyone on the computer or only for the current user. Installing for everyone asks for administrator approval.
- The setup detects an existing copy and reinstalls or upgrades it, adds Start menu and desktop shortcuts, and registers `.slate` files. Slate is offered under "Open with" for `.fdx` and `.fountain` files.
- Splash screen for at least three seconds at launch, with loading progress and the version.
- Slate logo on the program, window, taskbar and installer; shortcuts refresh to the current icon when Slate is reinstalled.

### Writing

- Industry-standard pages as you type: US Letter or A4, Courier Prime, page breaks, page numbers, (MORE) and (CONT'D).
- Screenplay, multicam and stage-play layouts.
- Tab and Enter move between elements the way screenwriters expect; Enter on an empty line opens an element picker; Ctrl+1 to 9 choose an element.
- Suggestions while typing for character names, extensions such as V.O. and O.S., scene intros, locations, times of day and transitions.
- Automatic (CONT'D) when a character speaks again in the same scene.
- Dual dialogue side by side.
- Bold, italic, underline, strikethrough and highlight on any part of a paragraph.
- Find and replace, spelling with an English dictionary, and a per-script word list.
- Character manager to rename a character everywhere and color their cues.
- Paragraph notes, project notes, alternate dialogue, custom elements and symbols.
- Curly quotes, dashes and automatic brackets for parentheticals, each optional.
- Word-by-word movement and selection, double- and triple-click selection, undo and redo.

### Planning

- Beat board with acts, colored beats, links to scenes and connections between beats.
- Scene cards that move scenes in the script when dragged.
- Outline with scene summaries, a story structure timeline, and a split view beside the page.
- Scene cards print or export as PDF, three to a page.
- Statistics: pages, scenes, words, dialogue per character, interior and exterior, day and night, scene lengths.

### Production

- Revision sets in the standard color sequence, with revision marks on changed paragraphs.
- Scene numbers in both margins, locked scene numbers with lettered inserts, and omitted scenes.
- Locked pages with A and B pages for new material.
- Breakdown tags, and scene, location, character, notes and breakdown reports with CSV export.
- Script compare against another file.
- Revision marks cover only the changed words; the asterisk sits beside the changed lines and revised text shows in the revision color.
- Final Draft files keep revision marks per word and their revision colors.

### Files

- Slate's own `.slate` files, saved with native open and save dialogs, recent scripts, and the last draft reopened at launch.
- Open Final Draft (`.fdx`), Fountain, plain text and text PDFs.
- Export Final Draft, Fountain, plain text, rich text (RTF) and PDF, with page range, watermark, header, footer and colored revision pages.
- Print through the system's PDF viewer.
- A copy of the script kept every five minutes, restorable from File > Versions.
- Templates for screenplay, TV one-hour, TV half-hour, multicam sitcom and stage play.

### Interface

- Ribbon with Home, File, Edit, Insert, View, Format, Tools, Production and Help tabs.
- Navigator with scene lengths, notes panel, status bar with page, scene, counts and zoom.
- Light and dark themes, focus mode, typewriter scrolling, read aloud and a sprint timer.

### Known limits

- Not yet tested on a real Windows machine, or with Chinese or Japanese input methods.
- The installers are not code-signed, so Windows SmartScreen warns on first launch.
- Final Draft files do not yet carry tags, locked pages or paragraph notes (waiting on a sample file from Final Draft that contains them).
- Live collaboration is not available.
