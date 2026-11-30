---
type: design
---

# Terminal sessions

## API proposal

A proposal for the surface between the Terminal window and the host. There is no public operation: agents get nothing ([Keep agents out of the terminal](../decisions/001-keep-agents-out-of-the-terminal.md)). Every method is private to the window. The proposal is written from the stories, not from the shipped service.

### Domain model

| Type | Visibility | Fields |
| --- | --- | --- |
| `Session` | private | `id: string` (unguessable), `rows: 2–500`, `cols: 2–1000`, `state: running \| exited \| gone` |
| `Output` | private | `session`, `offset: number` (bytes sent so far), `data: base64` (at most 32 KiB per event) |
| `Exit` | private | `session`, `offset`, `code?: number`, `signal?: string` |
| `Silence` | private | seconds since the host last heard from a session; drives replacement (90 s) and ending (180 s) |

### Methods

| Method | Visibility | Input | Result | Changes data |
| --- | --- | --- | --- | --- |
| `_open` | private | `{ rows, cols }` | `{ session }` | yes (starts a shell) |
| `_write` | private | `{ session, data: base64 }` (at most 64 KiB) | `null` | yes |
| `_resize` | private | `{ session, rows, cols }` | `null` | yes |
| `_ack` | private | `{ session, offset }` (also the heartbeat) | `{ offset, exit? }` | no |
| `_replay` | private | `{ session, from }` | `{ from, data, exit? }` | no |
| `_close` | private | `{ session }` | `null` | yes (ends the shell) |

### Events

| Event | Visibility | Payload | When |
| --- | --- | --- | --- |
| `output` | private | `Output` | The shell printed something. Offsets are contiguous; a gap makes the window ask for a replay. |
| `exit` | private | `Exit` | The shell ended. Sent to every open window; each window ignores any session that is not its own. |

### Examples (proposals)

```json
// _open { "rows": 32, "cols": 123 }
{ "session": "k3v9…" }

// _write { "session": "k3v9…", "data": "bHMK" }   (the bytes "ls\n")
null

// output event
{ "session": "k3v9…", "offset": 412, "data": "…" }

// exit event
{ "session": "k3v9…", "offset": 4096, "code": 2 }

// _open when eight sessions are open and none has been silent for 90 s
"8 terminals are open already. Close one first."
```

### Edge cases

- The shell is the host user’s login shell, started in their home folder with `TERM=xterm-256color` ([Open a shell](../stories/001-open-a-shell.md)).
- `_write` on an ended session fails with “This session has ended.”, and on an exited shell with “The shell has exited.” Bad base64 fails with “What was typed did not arrive whole.” Errors are sentences, not codes.
- `_resize` on an exited shell does nothing and is not an error. On a session the host no longer has it fails with “This session has ended.”
- `_close` never fails, even for a session that does not exist.
- `_replay` returns at most the last 384 KiB. If the window asks for older output, the answer starts later and `from` says where.
- The window calls `_ack` at least every 15 seconds. A session unheard for 180 seconds is ended with its shell. When eight sessions are open, a ninth replaces the one silent longest if it has been silent for 90 seconds or more, and otherwise fails; the replaced window is told why ([Run several sessions](../stories/013-run-several-sessions.md)).
- The host stops reading a shell’s output when it is 256 KiB ahead of what the window acknowledged. Typed input waits up to 1 MiB for a shell that is not reading; anything past that is dropped without a message (an open question on the index).
- A paste larger than one write is sent as several writes, in order. A window replaced by a ninth session gets “This session was ended to make room for a new one.” on its next call.
- When a shell exits the host waits up to half a second for its last output, then sends `exit`. The session stays replayable until the window closes it or goes silent.

### Rationale

Output is a numbered stream with acknowledgement, so a window that was away can ask for exactly what it missed ([Keep going through a dropped connection](../stories/007-keep-going-through-a-dropped-connection.md)) and the host can slow a command down instead of dropping its output ([Keep heavy output from freezing the window](../stories/015-keep-heavy-output-from-freezing-the-window.md)). The heartbeat is the same call as the acknowledgement, so nothing extra is sent. See [A session lives while its window is heard from](../decisions/005-a-session-lives-while-its-window-is-heard.md).

## Related

- Story: [Recover from a failed start](../stories/006-recover-from-a-failed-start.md)
- Story: [Keep going through a dropped connection](../stories/007-keep-going-through-a-dropped-connection.md)
- Story: [Leave no shells behind](../stories/008-leave-no-shells-behind.md)
- Story: [Run several sessions](../stories/013-run-several-sessions.md)
- Story: [Keep heavy output from freezing the window](../stories/015-keep-heavy-output-from-freezing-the-window.md)
- Story: [Let agents use the terminal](../stories/018-agents-and-shells.md)
- Decision: [Keep agents out of the terminal](../decisions/001-keep-agents-out-of-the-terminal.md)
- Decision: [A session lives while its window is heard from](../decisions/005-a-session-lives-while-its-window-is-heard.md)
