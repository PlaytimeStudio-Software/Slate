# Slate roadmap: toward a Final Draft-class screenwriting app

## Native Rust rewrite

Slate is being rewritten as a fully native Rust application (egui for the interface, no HTML). The Electron app described in the rest of this document is the reference for behavior and stays in the repository until the native app matches it.

### Done in the native app

- Script engine in `crates/slate-core`: model, layout table, pagination with (MORE)/(CONT'D), automatic (CONT'D), side-by-side dual dialogue, Fountain and Final Draft import and export, plain text and PDF export. It passes the same fixtures and pagination golden file as the JavaScript engine.
- Desktop app in `crates/slate-app`: pages drawn in Courier Prime with page gaps and numbers, typing with caret and selection across paragraphs, the Tab and Enter element flow, element shortcuts, bold/italic/underline per paragraph, grouped undo and redo, copy/cut/paste, the tabbed ribbon, Navigator with scene lengths, project notes, status bar with zoom and fit width, light and dark themes, the welcome window with recent scripts, title page editing.
- Files: open and save `.slate` files through native dialogs, open `.fdx`, `.fountain` and `.txt`, export FDX, Fountain, plain text and PDF, and reopen the last draft at launch.
- Windows setup with the license agreement (`build/native.nsi`).

### Still to port

| Area | Missing in the native app |
|---|---|
| Typing aids | Suggestions for names, locations, times and transitions; element picker on an empty line; typing options (curly quotes, dashes) |
| Editing | Inline bold/italic within a paragraph, find and replace, spelling, custom elements, alternate dialogue, input-method (IME) composition |
| Story tools | Beat board, outline, structure and connection views, scene reorder |
| Production | Revisions, track changes, scene numbering and locks, omitted scenes, tags, breakdowns, reports |
| Files | PDF import, RTF and HTML export, `.slate` and `.fdx` file association, icons in the ribbon and on the program file |
| Platform | macOS app bundle and Linux package, printing directly (PDF export is the print path), code signing |
| Other | Statistics view, read aloud, sprint timer, collaboration, paragraph-anchored notes |

The phases below remain the order of work; each is now carried out in the native app.

## Context

Slate is a desktop screenplay editor (vanilla JS in an Electron shell, ~3,000 lines) that installs and runs with no browser and no server. Source for a hosted collaboration server is kept in `worker/`. The goal is a tool that does what Final Draft does and produces the same industry-standard pages, in a window arranged the way Final Draft users expect (ribbon, page on a grey field, status bar) but drawn in Slate's own modern style.

The code review shows Slate is wide but shallow. Almost every Final Draft feature has an entry in the "All tools" palette (revisions, scene numbers, locked pages, tags, reports, beat board, FDX/Fountain/PDF import, title page, templates, collaboration). What is missing is the core that makes Final Draft feel like Final Draft: a paginated page you type on, exact industry formatting, smart Tab/Enter, SmartType autocomplete, inline text styling, and real file handling. The roadmap fixes the core first, then deepens the features that already exist.

Assumptions (change these and the order changes): ships as an installed desktop app (Electron shell around the existing HTML/CSS/JS, which stays free of runtime dependencies); US Letter first; writer-facing features before production features.

## What exists today

| Area | State | Where |
|---|---|---|
| Editor | One `contenteditable` paragraph per block; block = `[type, text, emphasis, id, metadata]` | `app.js` |
| Elements | Scene Heading, Action, Character, Dialogue, Parenthetical, Transition, Shot, General, Outline Action, custom | `app.js`, `tools.js` |
| Pagination | Exists only for print preview (54 lines/page, MORE/CONT'D, keep-with-next, locked pages) | `formats.js` `paginate()` |
| Import/export | FDX, Fountain, PDF text import, RTF, HTML, plain text, JSON backup, title page, templates | `formats.js` |
| Production | Revision sets, track changes, scene numbers, scene/page locks, omit, tags, reports, CSV | `production.js` |
| Story | Beat board, outline, structure view, beat flow, boneyard, scene reorder | `story.js` |
| Tools | Find/replace, character rename + colors, dual dialogue flag, symbol insert, read aloud, sprint timer, themes (Light/Dark), backups | `tools.js` |
| Collaboration | Room codes, polling, three-way merge by block id, chat | `collaboration.js`, `index.js` (worker) |

## Gaps found in review

This list records the state at the first review. The local web server and GitHub Pages workflow it mentions have since been removed.

1. **Repo layout is broken.** Files were uploaded flat. `package.json`, `build.mjs`, `dev.mjs`, `pages.yml`, and the README all expect `dist/`, `dist/vendor/`, `scripts/`, `worker/`, `drizzle/meta/`, `.github/workflows/`. The file named `download` is the `.gitignore`. `npm start` cannot work as committed.
2. **No page on screen.** The editor is one endless sheet with a hard-coded "1." Page count, page breaks, and MORE/CONT'D are invisible until print preview. Footer shows words and scenes, not pages.
3. **Formatting is approximate.** Editor margins are percentages (`style.css`: character 38%, dialogue 20%/17%); print uses a separate character-column table. The two disagree, and neither is specified in inches. Courier New 16px, not 12pt Courier Prime-style.
4. **Tab and Enter are not Final Draft's.** Tab cycles through every element type in list order. Enter has a small fixed map. No Enter-on-empty-line element menu, no Tab from Action to Character, no Tab from Dialogue to Parenthetical.
5. **No SmartType.** No autocomplete for character names, locations, INT./EXT., times of day, transitions, or extensions (V.O., O.S.).
6. **Styling is whole-paragraph only.** Bold/italic/underline apply to the entire block (`block[2]`), so a single emphasized word is impossible. FDX and Fountain imports with inline emphasis lose it.
7. **No automatic (CONT'D)** on a character who speaks again in the same scene; it only appears at page breaks in print.
8. **Dual dialogue is a flag,** not rendered side by side in the editor.
9. **One document, in localStorage.** Single key `slate-screenplay-v1`, ~5 MB cap, no document list, no Open/Save to disk, no recent files, no autosave versions beyond the backups tool.
10. **Undo is heavy and too granular.** Full JSON snapshot on every `beforeinput` (every keystroke), capped at 80, so undo steps back one character and history is short.
11. **Every structural edit re-renders the whole script** (`renderEditor()` rebuilds all paragraphs). Fine for 20 blocks; slow at 120 pages (~3,000 blocks). Selection cannot span paragraphs, so multi-paragraph select/copy/cut/delete does not work.
12. **Thin keyboard map and hidden features.** Only Ctrl+Z/S/F are bound; no element shortcuts. About 35 tools sit behind one "All tools" dialog, each opening a modal, so most of the app is out of sight while writing.
13. **Spelling is four regexes** plus the browser's spellcheck; no thesaurus, no per-script dictionary.
14. **Collaboration polls** and fails the merge when two people edit the same paragraph; no presence or remote cursors. Worker identity depends on a host-specific header (`oai-authenticated-user-id`).
15. **No tests, no lint, no CI** beyond the manual Pages deploy.
16. **Letter only.** No A4, no stage/TV/multicam template formatting beyond block presets.

## Roadmap

### Phase 0: Make the repo buildable (done)
- Restore the directory layout the scripts expect; rename `download` to `.gitignore`.
- Confirm `npm start` and `npm run check` pass; add a CI workflow that runs `check`.
- Add a test runner (`node --test`) with fixtures: FDX, Fountain, and a pagination golden file.

### Phase 1: The page (done)
- One layout spec used by both editor and print: the column table in `formats.js` (`screenplaySettings`), at 10 characters and 6 lines per inch on a US Letter page with 54 lines. Action runs 1.5"–7.5", Character starts at 3.7", Dialogue at 2.5", Parenthetical at 3.1", Transition ends at 7.5".
- Courier Prime (OFL) is bundled so line breaks match on every machine.
- The editor shows real pages while typing: page gaps, page numbers, (MORE) and (CONT'D), drawn from the same `paginate()` the print preview uses.
- Page X of Y in the status bar, scene length in eighths in the Navigator, and a zoom slider with fit-width.
- Left for later: pagination reruns over the whole script on each edit (make it incremental with the editor engine in phase 3); elements that do not print, such as outline cues, still take space on screen, so a page containing them is taller than a sheet.

### Phase 2: Typing behavior (done)
- Enter moves to the element that usually follows (Scene Heading to Action, Character to Dialogue, Dialogue to Action, Transition to Scene Heading); Enter on an empty line opens an element picker.
- Tab moves to the likely next element: an empty Action becomes a Character, Tab after a cue or speech starts a Parenthetical, Tab in a Scene Heading adds the " - " before the time of day. Shift+Tab steps back through all elements.
- Ctrl/Cmd+1..9 set the element directly.
- Suggestions while typing, built from the script: character names (the other speaker in an exchange first), extensions such as V.O. and O.S., scene intros, locations, times of day, and transitions. Tab or Enter accepts.
- (CONT'D) is added automatically, on screen and in print, when a character speaks again in the same scene.
- Dual dialogue is laid out side by side in the editor, print, PDF and plain text. RTF export still stacks the two speeches.
- Typing options (Tools tab): automatic (CONT'D), brackets on new parentheticals, curly quotes, and dashes from two hyphens. The last two are off by default.
- Scene Headings, Characters, Transitions and Shots are written in capitals to FDX and Fountain.

### Phase 3: Editor engine
- Inline styling runs (bold, italic, underline, strikethrough, highlight, color) stored as ranges inside a block; migrate `block[2]`; round-trip through FDX `<Text Style>` and Fountain `*`/`_`.
- Selection across paragraphs: move to a single `contenteditable` root (or a managed selection model) so select, copy, cut, paste, and delete work across blocks. Paste keeps element types from Slate/FDX/Fountain and infers them from plain text.
- Patch the DOM per block instead of full re-render; virtualize off-screen pages for long scripts.
- Undo as coalesced operations (typing runs group by pause/word), no fixed 80-step cap.
- This is the largest single piece of work. Decision to make at the start of the phase: keep extending the hand-rolled editor, or adopt an editor framework (ProseMirror is the usual choice) and drop the zero-dependency promise.

### Phase 4: Documents and files
- Document library: multiple scripts, recent list, duplicate, delete; store in IndexedDB instead of localStorage.
- Open/Save/Save As to real files through native dialogs, with `.fdx` and Slate files opening on double-click and a recent-files list. Native format stays JSON; `.fdx` open/save without loss is the compatibility target.
- Timed autosave with restorable versions (fold the existing backups tool into this).
- Code-signed installers and automatic updates.
- FDX fidelity pass: title page, scene numbers, revisions, locked pages, dual dialogue, notes, tags, SmartType lists, and unknown elements preserved on round trip.
- A4 page size; template formats (TV half-hour, one-hour, multicam, stage play) with their own element margins.

### Phase 5: Look and feel
The window follows the arrangement screenwriters know from Final Draft, drawn in Slate's own flat style, palette and icons: a quick-access row (logo, undo, redo, title, collaboration), a tabbed ribbon (Home, File, Edit, View, Format, Insert, Document, Tools, Production, Help), the page on a grey field with the Navigator and Script notes as panels that can be hidden, a status bar (scene, page, counts, element, zoom), and a welcome window at launch. This shell is in place (`dist/ribbon.js`, `dist/ribbon.css`). Remaining work:

- **Ribbon:** inline-style, alignment and clipboard controls once the editor supports them; a recent-scripts list in the welcome window once there is a document library.
- **Navigator:** the "Scenes" subtab row gains Characters and Tags; scene rows gain page number, length, and color.
- **Inspector:** project notes and paragraph-anchored notes shown together, filterable; tools that benefit from staying open (find and replace, revisions) dock here instead of a modal.
- **All tools:** stays as the single entry point to every command; add search-as-you-type ranking, shortcuts shown per command, and a Ctrl/Cmd+K binding.
- **Page area:** autocomplete dropdown and page-break markers styled with the existing palette.
- **Consistency:** new dialogs and panels reuse the existing classes (`tool-dialog`, `tool-row`, `slate-format-form`, `primary`, `add-note`) and the charcoal palette; finish the Dark theme for every panel; use Slate's own feature names rather than Final Draft's trademarked terms.
- Accessibility pass: full keyboard reach, contrast, screen reader labels.

### Phase 6: Story tools depth
- Beat board: free-form canvas with drag, colors, and links to scenes; outline lane above the script showing beats against page count.
- Scene cards (index card view) with drag reorder, summaries, and colors, printable.
- Character tools: per-character dialogue report, highlight, arc beats, name database.
- Script notes anchored to text ranges, with types/colors and a notes navigator; general notes panel.
- Alternate dialogue stored per speech with quick switching (exists; needs inline UI).

### Phase 7: Production depth
- Revision mode end to end: standard color sequence, revision marks (asterisks) in the right margin, colored pages in PDF, A/B pages and A/B scenes when locked, omitted scene stubs, header with revision date.
- Reports: scene, location, character, cast, script notes, statistics; export CSV/PDF.
- Tagging/breakdown with categories and export for scheduling tools.
- PDF export with watermark, selectable page ranges, scene number sides, title page, header/footer editor.
- Script compare between two drafts or files.

### Phase 8: Collaboration and writing aids
- Replace polling with WebSocket (Durable Object) sessions; per-paragraph or CRDT merging so same-paragraph edits do not fail; presence and remote cursors.
- Stand up a hosted server and point the desktop app at it; until then collaboration is unavailable in the app.
- Host-independent auth for the Worker (replace the `oai-authenticated-user-id` dependency).
- Spelling with a real dictionary and per-script word list; thesaurus; text-to-speech with per-character voices (extends read aloud).
- Statistics view: pages per scene, dialogue share per character, interior/exterior and day/night split.

## Order and sizing

| Phase | Depends on | Size |
|---|---|---|
| 0 Repo | none | small |
| 1 Page | 0 | medium |
| 2 Typing | 1 | medium |
| 3 Engine | 1 | large |
| 4 Files | 0 (FDX styles need 3) | medium |
| 5 Look and feel | 1, 2 | medium |
| 6 Story | 3, 5 | medium |
| 7 Production | 1, 3 | large |
| 8 Collaboration, aids | 3 | large |

Phases 0–2 alone make Slate feel like a screenwriting program instead of a styled text editor. Phases 3–4 make it safe for a full-length script. Phases 5–8 are parity work.
