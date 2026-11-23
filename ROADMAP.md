# Slate roadmap: toward a Final Draft-class screenwriting app

## Context

Slate is a desktop screenplay editor (vanilla JS in an Electron shell, ~3,000 lines) with a Cloudflare Worker / local Node backend for shared sessions. The goal is a tool that does what Final Draft does and produces the same industry-standard pages, inside Slate's existing interface. The current HTML/CSS layout is the GUI and is kept; it does not imitate Final Draft's window.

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
| Tools | Find/replace, character rename + colors, dual dialogue flag, symbol insert, read aloud, sprint timer, themes (Light/Midnight), backups | `tools.js` |
| Collaboration | Room codes, polling, three-way merge by block id, chat | `collaboration.js`, `index.js` (worker) |

## Gaps found in review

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

### Phase 1: The page (the core Final Draft feel)
- One layout spec, in inches, used by both editor and print: Scene Heading/Action 1.5"–7.5", Character 3.7", Dialogue 2.5"–6.0", Parenthetical 3.1"–5.6", Transition right-aligned to 7.5", 12pt Courier, 6 lines per inch, 54–55 lines per page.
- Bundle a Courier screenplay font (Courier Prime, OFL) so line breaks match across machines.
- Live pagination in the editor: reuse `paginate()` from `formats.js` to draw page breaks, page numbers, and MORE/CONT'D between pages while typing. Paginate incrementally from the edited block forward.
- Page count and "page X of Y" in the footer; scene length in eighths in the navigator.
- Zoom as a continuous control with fit-width.

### Phase 2: Typing behavior
- Final Draft Tab/Enter matrix per element, with the Enter-on-empty-line element picker.
- Ctrl/Cmd+1..9 element shortcuts; element shown and changeable from the toolbar (already there).
- SmartType lists built from the script: characters, locations, times of day, scene intros, transitions, extensions. Inline dropdown, accept with Tab/Enter.
- Automatic (CONT'D) for consecutive speeches by the same character; automatic uppercase for headings/characters/transitions (exists via CSS, needs to hold on export).
- Smart quotes, double-dash, and auto-parentheses options.
- Dual dialogue rendered side by side in editor and print.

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
The current `index.html` and CSS files are the GUI. The layout stays as it is: header (brand, title, Import/Export), tab row (Script / Beat board / Statistics, plus New, Focus mode, All tools), Navigator on the left, toolbar and page in the middle, Script notes on the right, footer status line. No menu bar, ruler, or redesign. New features are fitted into those existing regions.

- **Toolbar:** add the missing inline-style and alignment buttons, dual dialogue, and a continuous zoom next to the existing controls.
- **Footer:** page X of Y and current scene beside the existing word/scene counts and element name.
- **Navigator:** the "Scenes" subtab row gains Characters and Tags; scene rows gain page number, length, and color.
- **Inspector:** project notes and paragraph-anchored notes shown together, filterable; tools that benefit from staying open (find and replace, revisions) dock here instead of a modal.
- **All tools:** stays as the single entry point to every command; add search-as-you-type ranking, shortcuts shown per command, and a Ctrl/Cmd+K binding.
- **Page area:** autocomplete dropdown and page-break markers styled with the existing palette.
- **Consistency:** new dialogs and panels reuse the existing classes (`tool-dialog`, `tool-row`, `slate-format-form`, `primary`, `add-note`) and the green palette; finish the Midnight theme for every panel; use Slate's own feature names rather than Final Draft's trademarked terms.
- **Cleanup:** remove unused rules left in `style.css` (`.studio`, `.avatar`, `.project-note`, `.writing-tip`, `.note-intro`); fix the narrow-width breakpoints that hide the Navigator and workspace actions with no way to reach them.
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
