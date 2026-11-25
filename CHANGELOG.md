# Changelog

All notable changes to Slate are recorded here.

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
