# Updates

## The update message

Slate checks for a newer version when it starts and every three hours while it is open. When one is out, a message appears at the bottom right with the new version's notes and three buttons:

- **Update Now** downloads it, then offers **Install and Restart**.
- **Later** hides the message until Slate next starts.
- **Skip This Version** stops the message for that version. A later version is offered again.

Install and Restart closes Slate and opens the setup for the new version. Your draft is kept, even if it has unsaved changes, and reopens after the update. Nothing installs without a click.

## Checking by hand

**Help > Check for Updates** shows your version and has:

- **Check Now** looks for a newer version.
- **Download**, then **Install and Restart**.
- **Update source:** the Slate updates folder on the studio's Huddle server by default. It can also be a shared folder that holds `latest.json` and the setup, or the web address of another `latest.json`.
- The tick box turns the automatic check and message on or off.

Every update is checked before it runs: it must be signed by Playtime Studio, and the setup must match its checksum.

## If no message ever appears

If the Huddle server cannot be reached, the automatic check fails quietly. Open **Help > Check for Updates** and press Check Now to see the error.
