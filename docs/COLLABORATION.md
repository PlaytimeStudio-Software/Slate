# Live collaboration design (Phase 9)

Status: proposal. Nothing here is built yet; building starts once this design is approved.

## What writers get

Two or more people write in the same script at the same time, each on their own computer.

- **File > Live session** opens a small window: **Your name**, **Room**, and **Connect**. Everyone who types the same room name is in the same session. The first person to connect hosts; the others join and receive the host's script.
- Each person has a color. Their caret and selection show on the page in that color with a name tag, and the Navigator shows a colored dot beside the scene each person is in.
- Typing, new paragraphs, element changes, styles, scene moves on the scene cards, notes, beats, title page, revision sets and marks all reach everyone within a moment.
- **Undo is your own.** Ctrl+Z takes back your last change, not a co-writer's.
- A **Chat** tab in the right-hand panel, beside Script notes.
- **Follow** next to a name keeps your view on that person's caret; **Following** stops it.
- The host can tick **Guests can only watch** for a table read or a review.
- The host presses **End session**; a guest presses **Leave** and keeps a copy of the script, which they can save under their own name.

## What Forge3D already does

Forge3D's Live Session (`src/main/live.ts` and `src/main/huddle.ts` in the Forge3D repository) works through Huddle at `https://huddle.playtime.studio`. Slate reuses that path so no new server is needed. From Forge3D's side, Huddle offers:

| Step | Request | What comes back |
|---|---|---|
| Server settings | `GET /api/config` | `{ authEnabled, accessCodeRequired }` |
| Sign-in | A browser window opens `/auth/login?next=/api/me`; the session cookie is kept | `GET /api/me` answers 200 while signed in (Forge3D keeps it two weeks) |
| Connect | Socket.IO over WebSocket at `/socket.io/?EIO=4&transport=websocket`, with `{ code }` as the auth payload when an access code is required | |
| Enter a room | `forge-hello` with `{ room, name, want: "auto" \| "host" \| "guest" }` | `{ role: "host" \| "guest", name, people: [{ id, name, host }] }`, or `{ error, nohost, hosted }` |
| Relay | `forge-frame` events carry HTTP requests and responses in pieces of 120,000 characters between a guest and the host | |

The host's app runs a small web server on the computer itself, and Huddle relays guests' requests to it. That server has four routes, and Slate keeps the same four so the relay works unchanged:

- `POST /live/join` with `{ code, name }` returns `{ peer, token, idBase, snapshot, peers, viewOnly, at }`.
- `GET /live/events?token=…&since=n` is a stream of server-sent events, each with an increasing `id`. A guest that reconnects passes the last id it saw and receives what it missed, or a fresh snapshot after a long gap.
- `POST /live/send` with `{ token, msg }` sends a change, presence or a chat line to the host.
- `POST /live/leave`.

The host is the authority: every change goes through the host, which puts it in one order and sends it to everyone. There is no peer-to-peer merging.

## How Slate keeps the script in step

### Changes are made per paragraph

Every paragraph already has a stable `id` (`Block.id`, kept unique by `Script::ensure_ids`). Changes name paragraphs by id, never by position, so a paragraph added above yours does not shift what you are editing.

| Change | Example |
|---|---|
| Edit text | `{ "t": "edit", "block": 418, "at": 12, "remove": 5, "text": "quietly", "styles": [...], "base": 37 }` |
| Add paragraphs | `{ "t": "insert", "after": 418, "blocks": [{ "id": 902, "kind": "Dialogue", "text": "..." }] }` |
| Remove paragraphs | `{ "t": "remove", "blocks": [419, 420] }` |
| Change a paragraph's settings | `{ "t": "block", "block": 418, "kind": "Character", "dual": false, "note": "..." }` |
| Move scenes | `{ "t": "move", "blocks": [500, 501, 502], "after": 120 }` |
| Change the script around the text | `{ "t": "script", "field": "title_page", "value": {...} }` for the title page, options, revision sets, tags, beats, acts, project notes, character colors and voices |

`base` is the paragraph's version when the writer made the edit. Each paragraph carries a version number that the host raises on every change to it.

### Two people in the same paragraph

If an edit arrives with an old `base`, the host shifts its `at` past the edits that came in since, in the same paragraph, and then applies it. For example: Ana inserts "slowly " at 9 while Ben deletes the word at 20 to 26. Ben's edit was made against the version before Ana's, so the host moves it from 20 to 27 and both changes survive. Two edits to the very same characters keep the one the host received second.

This is a small form of operational transformation, limited to one paragraph's characters. It is enough because the host decides the order, and screenplay paragraphs are short. A full CRDT library (for example `yrs`) would also work, but it adds a large dependency and a second copy of the script in its own format, which then has to be kept in step with Slate's model, layout and revision marks.

New paragraph ids come from each person's own range (`idBase` from `/live/join`), so two people adding paragraphs at once never pick the same id.

### Undo

Each person's undo list holds only their own changes. Undo sends the opposite change (re-insert the removed text, remove the added paragraph) through the host like any other change, shifted past whatever co-writers did since. If a co-writer has since removed the paragraph, the undo is skipped with a note in the status bar.

### Revision marks

Marks stay with the writer who made the change. The writer's Slate works out the marks and deleted text as it does now (`Editor::track_revisions`) and sends them with the edit (`styles`, and `deleted` and `removed` in the paragraph). Everyone's pages then show the same marks. Turning Mark changes on or off and choosing the revision set are script changes, so they reach everyone.

### Presence and chat

- **Presence** is `{ "t": "presence", "block": 418, "at": 12, "anchor": [418, 4], "scene": 37, "view": "script" }`, sent at most ten times a second while the caret moves. It isn't kept in the log: a guest that reconnects gets everyone's latest presence, not the history.
- **Chat** is `{ "t": "chat", "text": "Cut the gull?" }`. The host keeps the last 4,000 lines and sends them to anyone who joins.

### Joining, saving and reconnecting

- **Joining**: if the guest's current draft has unsaved changes, Slate asks before replacing it with the host's (**Join** or **Cancel**), as Forge3D does.
- **Saving**: the host's file is the master. A guest's Save writes a copy, and Slate says so in the Save dialog. Every computer still keeps its own five-minute versions.
- **Reconnecting**: a guest who loses the connection keeps writing. Their changes wait and are sent when the link is back, each with its `base` so the host can shift it. After two minutes away, a guest reloads the host's script; changes they made while away are kept as a separate draft they can open, not lost.
- **Host leaves**: guests are told and keep their copy. The session can be started again with the same room name.

## Work needed outside Slate

These depend on Huddle. The Huddle repository on GitHub is empty, so they need checking against the server itself.

1. **Keeping Slate and Forge3D rooms apart.** Room names are shared, and the events are called `forge-hello` and `forge-frame`; a guest's error says "Nobody is hosting Forge3D". A Slate writer and a Forge3D artist using the same room name would meet each other.
   - Without changing Huddle: Slate puts `slate-` in front of every room name it sends (the writer types `lighthouse`; Huddle sees `slate-lighthouse`).
   - Better: `forge-hello` takes an `app` field (`"slate"` or `"forge3d"`) and Huddle keeps each room's apps apart. The messages would also need to say "hosting Slate".
2. **Signing in without a browser inside the app.** Forge3D shows Huddle's sign-in page in its own browser window and reads the cookie from it. Slate has no built-in browser. Either:
   - Slate opens a small WebView2 window (the `wry` crate; WebView2 comes with Windows 10 and 11) and reads Huddle's cookie from it. No Huddle change, but a new dependency.
   - Or Huddle adds a sign-in that returns a token to the app. Slate opens the normal browser at `/auth/login?next=/api/app-token?redirect=http://127.0.0.1:<port>/signed-in`, and Huddle sends a token back to a short-lived listener in Slate. Slate keeps the token in Windows Credential Manager. This is cleaner, and the browser's saved passwords work.
3. **The Huddle call page** shows who is connected from Forge3D. It would need to show Slate writers too.

## How it would be built in Slate

- A `live` module in `crates/slate-app` with: the host's local server (`tiny_http`), the Huddle link (WebSocket through `tungstenite`, with the same small Socket.IO framing Forge3D writes itself), and the guest's event stream.
- Changes are applied by a new `Editor::apply(change)`, and the editor produces changes for every local edit. Undo and redo move to change lists.
- Presence drawing in `view.rs` (colored carets and name tags), and the Live session window and Chat tab in `main.rs`.
- Tests run two `Editor`s through a host in memory: concurrent edits in one paragraph, adding and removing paragraphs on both sides, undo after a co-writer's change, reconnecting with missed changes, and joining a script with revision marks.

Suggested order:

1. Change messages and the host's ordering, tested in memory.
2. Live session between two Slate windows on one computer, without Huddle.
3. Through Huddle: sign-in, rooms, relay and reconnecting.
4. Carets, name tags, Follow and the Navigator dots.
5. Chat, Guests can only watch, and the Help guide.

## Decisions for you

1. Rooms: the `slate-` prefix now, or ask for an `app` field in Huddle?
2. Sign-in: a WebView2 window in Slate, or a token sign-in added to Huddle?
3. Is local network hosting, without Huddle, ever wanted? Forge3D has it; this design leaves it out, as you chose.
4. Should guests be able to save into the host's file (for example, a shared folder), or only save copies?
