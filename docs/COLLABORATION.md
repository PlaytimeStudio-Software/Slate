# Live collaboration design (Phase 9)

Status: the local network path is built (`crates/slate-core/src/sync.rs`, `crates/slate-app/src/live.rs`). Sessions through Huddle are not built yet; they wait on the Huddle sign-in endpoints below.

## What writers get

Two or more people write in the same script at the same time, each on their own computer.

- **File > Live session** opens a small window with two ways in:
  - **Through Huddle**: **Room** and **Connect**. Everyone who types the same room name is in the same session. The first person to connect hosts; the others join and receive the host's script. Signing in to Huddle happens in the web browser; see [Signing in](#signing-in-to-huddle).
  - **On the local network**: the host presses **Start hosting** and reads out the **Address** (for example `192.168.1.20:7448`) and an eight-digit **Code**; a guest types both and presses **Join**. This works in the office without Huddle or the internet. Windows may ask the host to let Slate through the firewall.
- **Your name** is shown to the others. With Huddle it comes from the Huddle account.
- Each person has a color. Their caret and selection show on the page in that color with a name tag, and the Navigator shows a colored dot beside the scene each person is in.
- Typing, new paragraphs, element changes, styles, scene moves on the scene cards, notes, beats, title page, revision sets and marks all reach everyone within a moment.
- **Undo is your own.** Ctrl+Z takes back your last change, not a co-writer's.
- A **Chat** tab in the right-hand panel, beside Script notes.
- **Follow** next to a name keeps your view on that person's caret; **Following** stops it.
- The host can tick **Guests can only watch** for a table read or a review.
- A guest presses **Leave**. The host's button says **Leave** while someone can take over hosting, and **End session** when nobody can.

### Guests cannot save

Only the host's copy of the script is kept. While someone is a guest:

- **Save**, **Save as**, every **Export**, **Print** and **Versions** are turned off, and Ctrl+S only shows "Only the host can save during a live session" in the status bar.
- Slate does not keep five-minute versions of the shared script, and does not keep it as the last draft to reopen at launch.
- Copy still works, so the clipboard is the one way text leaves the session.
- When a guest leaves, or the session ends, the shared script closes and the guest's own draft from before they joined comes back, with its unsaved changes.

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

Every paragraph already has a stable `id` (`Block.id`, kept unique by `Script::ensure_ids`). Changes name paragraphs by id, never by position, so a paragraph added above yours does not shift what you are editing. Each frame, Slate compares the script with what it last shared (`sync::diff`) and sends the differences:

| Change | Example |
|---|---|
| A paragraph's text, styles and settings | `{ "t": "paragraph", "block": { "id": 418, "kind": "Action", "text": "..." }, "base": { ...the sender's previous copy... } }` |
| Add paragraphs | `{ "t": "insert", "after": 418, "blocks": [{ "id": 902, "kind": "Dialogue", "text": "..." }] }` |
| Remove paragraphs | `{ "t": "remove", "ids": [419, 420] }` |
| Move paragraphs | `{ "t": "order", "ids": [ ...every paragraph id in the new order... ] }` |
| Everything around the text | `{ "t": "meta", "script": { ...title page, options, revision sets, tags, beats, notes, character colors and voices... } }` |

Screenplay paragraphs are short, so a changed paragraph is sent whole, with the sender's previous copy as `base`.

### Two people in the same paragraph

The host compares three copies: `base`, its own current paragraph, and the sender's. If the two changes touch different characters, both are kept: Ana inserts "slow " in "The beam sweeps the water." while Ben adds "black " before "water", and the host makes "The slow beam sweeps the black water." If they touch the same characters, the change that reached the host last wins. The host then sends the resulting paragraph to everyone.

### Guests ahead of the host

A guest types faster than the host can answer, so the host's copy that comes back may lack the guest's newest letters. Each change a guest sends carries a number, and the host sends that number back with the result. The guest keeps the host's script as it last heard it, plus the changes the host hasn't confirmed yet, and replays those on top of every message from the host. That way nothing the guest typed is ever taken for a deletion.

New paragraph ids come from each person's own range (`id_base` from `/live/join`, a million ids apart, above every id already in the script), so two people adding paragraphs at once never pick the same id.

### Undo

Each person's undo list holds only their own steps. Every co-writer's change is also applied to the copies the undo list keeps, so Ctrl+Z puts back your own earlier text while keeping what others wrote since; the result is shared like any other change.

### Revision marks

Marks stay with the writer who made the change. The writer's Slate works out the marks and deleted text as it does now (`Editor::track_revisions`) and sends them with the edit (`styles`, and `deleted` and `removed` in the paragraph). Everyone's pages then show the same marks. Turning Mark changes on or off and choosing the revision set are script changes, so they reach everyone.

### Presence and chat

- **Presence** is `{ "t": "presence", "from": "guest-1", "caret": { "block": 418, "offset": 12 }, "anchor": { "block": 418, "offset": 4 } }`, sent at most ten times a second while the caret moves, and not kept in the host's log.
- **Chat** is `{ "t": "chat", "from": "guest-1", "text": "Cut the gull?" }`. The host keeps the lines and sends them to anyone who joins later.

### Joining, saving and reconnecting

- **Joining**: the guest's own draft is set aside, unsaved changes included, and comes back when they leave. Nothing asks them to save first.
- **Saving**: only the host saves; see [Guests cannot save](#guests-cannot-save). The host's five-minute versions include everyone's changes.
- **Reconnecting**: a guest who loses the connection keeps writing. Their changes wait and are sent when the link is back, and the guest catches up on what the host sent meanwhile; a guest who missed more than the host's last 4,000 messages gets the whole script again. After two minutes without the host, the guest leaves the session and their own script comes back.
- **Host leaves**: unless guests may only watch, the host sends `{ "t": "handoff", "to": "guest-1", "name": "Ben", "address": "192.168.1.20:7448", "code": "..." }`, sealed like every message, naming the guest who joined first and is still connected. That guest starts hosting on its own computer with the new code; everyone else joins it there, retrying for 30 seconds, and sends again the changes the old host never confirmed. With nobody to take over, guests are told the session ended, the shared script closes, and their own draft comes back.

## Telling Slate and Forge3D apart

Slate does this itself, so Huddle needs no change for it:

- Slate puts `slate-` in front of the room name it sends in `forge-hello`. A writer types `lighthouse`; Huddle sees `slate-lighthouse`, which no Forge3D user will type.
- As a second guard, Slate's `/live/join` answer includes `"app": "slate"` and the Slate version. A guest that gets an answer without it (a Forge3D host, or another program on the address) leaves at once with "That room or address is not hosting Slate". The local network path relies on this check alone.
- Slate's host refuses a join request that does not say `"app": "slate"`, so a Forge3D guest cannot load a script.

## Signing in to Huddle

The writer signs in to Huddle in their normal web browser, and Huddle hands Slate a token. This is the standard way for desktop apps (OAuth 2.0 authorization code with PKCE and a loopback redirect, RFC 8252):

1. Slate starts listening on `http://127.0.0.1:<free port>/huddle` for a few minutes, makes a random `verifier`, and opens the browser at
   `https://huddle.playtime.studio/auth/app?app=slate&redirect=http://127.0.0.1:<port>/huddle&challenge=<SHA-256 of verifier>&state=<random>`.
2. If the browser is already signed in to Huddle, Huddle goes straight on; otherwise it shows its sign-in page first. Huddle then asks "Let Slate on this computer use your Huddle account?" with **Allow** and **Cancel**.
3. Huddle redirects to `http://127.0.0.1:<port>/huddle?code=<one-time code>&state=…`. Slate checks `state`, shows "Signed in. You can close this tab." in the browser, and closes the listener.
4. Slate posts `{ code, verifier }` to `https://huddle.playtime.studio/api/app-token` and gets `{ token, name, expires }`.
5. Slate keeps the token in Windows Credential Manager (never in its settings file) and sends it as `Authorization: Bearer <token>` to `/api/me` and in the Socket.IO auth payload, next to the access code.
6. When the token expires or Huddle refuses it, Slate shows **Sign in to Huddle** again. **Sign out** in the Live session window deletes the token.

### Needed in Huddle

The Huddle server code is not in the GitHub repository (it is empty), so these are written as a request:

| Endpoint | Does |
|---|---|
| `GET /auth/app?app&redirect&challenge&state` | Signs the user in if needed, asks them to allow the app, then redirects to `redirect` with a one-time `code` (valid five minutes) and the same `state`. Accepts only `http://127.0.0.1:<port>/...` and `http://localhost:<port>/...` redirects. |
| `POST /api/app-token` with `{ code, verifier }` | Checks the code and that SHA-256 of `verifier` matches `challenge`, then returns `{ token, name, expires }`. The token is tied to the user and the app name. |
| `/api/me` and the Socket.IO connection | Accept `Authorization: Bearer <token>` (Socket.IO: `{ token }` in the auth payload) as well as the existing cookie. |
| Account page | Lists signed-in apps with a **Sign out** button for each. |

Until Huddle has these, Slate's Huddle path can't sign in; the local network path works without them.

## The local network path

Same live server and messages as through Huddle; only the way in differs.

- The host listens on port 7448 on all network addresses (Forge3D uses 7447, so both can host at once) and shows each address with a copy button.
- Joining needs the eight-digit code, with a limit on wrong tries (five, then a pause that grows).
- Traffic stays inside the office network and is encrypted. The session code never crosses the network: host and guest each turn it into the same key with a password exchange (SPAKE2), so someone listening learns nothing they could use to guess the code, and each wrong guess needs a fresh attempt that the host counts. Everything after the first exchange is sealed with that key (XChaCha20-Poly1305), numbered so a recorded request can't be replayed. Through Huddle, the connection to the server is encrypted (HTTPS), and the Huddle server relays the script between people.
- No internet sharing (Forge3D's Cloudflare tunnel) is planned; Huddle covers people outside the office.

## How it would be built in Slate

- A `live` module in `crates/slate-app` with: the host's local server (a small HTTP server on Rust's own sockets), the Huddle link (WebSocket through `tungstenite`, with the same small Socket.IO framing Forge3D writes itself), the guest's event stream, and the browser sign-in listener. The token goes in Windows Credential Manager through the `keyring` crate.
- Changes are applied by a new `Editor::apply(change)`, and the editor produces changes for every local edit. Undo and redo move to change lists.
- Presence drawing in `view.rs` (colored carets and name tags), and the Live session window and Chat tab in `main.rs`.
- Tests run two `Editor`s through a host in memory: concurrent edits in one paragraph, adding and removing paragraphs on both sides, undo after a co-writer's change, reconnecting with missed changes, and joining a script with revision marks.

Suggested order:

1. Change messages and the host's ordering, tested in memory.
2. The local network path, tested with two Slate windows on one computer, with guests unable to save.
3. Carets, name tags, Follow and the Navigator dots.
4. Chat, Guests can only watch, and the Help guide.
5. Through Huddle: browser sign-in, `slate-` rooms, relay and reconnecting, once Huddle has the sign-in endpoints above.

## Decisions made

| Question | Decision |
|---|---|
| Keeping Slate and Forge3D sessions apart | Slate does it: `slate-` room names, and host and guest check each other's app. |
| Signing in | In the web browser, handed to Slate with a token; needs the Huddle endpoints above. |
| Local network | Yes, as well as Huddle. |
| Guests saving | No. Guests cannot save, export or print the shared script. |
