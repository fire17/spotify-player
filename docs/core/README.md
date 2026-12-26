# Application core

A future UI can link the Rust library directly or communicate with a local child process through standard input and output. The library depends only on Serde and serde_json. It has no network, device, terminal, database, authentication or rendering dependencies.

The Spotify client still owns OAuth, device commands and playback. The standalone bridge operates on supplied data and never signs in, modifies a playlist or starts audio. It is safe to test with generated metadata. [Feature audit](gaps.md) · [Quality gates](BUDGETS.md)

## Five-minute integration

Build the offline bridge from the workspace root with stable Rust.

```sh
cargo build --locked --release -p spotify-player-core --bin spotify-player-bridge
echo '{"version":1,"id":1,"command":{"op":"preview","before":[],"desired":[],"mode":"archive"}}' | target/release/spotify-player-bridge
```

The process writes one complete response for each input line. Keep it alive to avoid process startup during interactions. A successful empty preview looks like this.

```json
{"version":1,"id":1,"ok":{"type":"plan","value":{"after":[],"add":[],"remove_indices":[],"reorder":false}}}
```

Use [the Python client example](../../examples/core_client.py) for a subprocess round trip with no Spotify account. Run it with `python3 examples/core_client.py target/release/spotify-player-bridge`. Windows users should include the executable's `.exe` suffix.

## Embed without a subprocess

Choose an interface based on your application. All of them use the same versioned JSON envelope for the six offline operations. Rust callers can also use the typed modules directly, including `Timeline`, `SleepTimer` and `volume`. These three helpers currently have no wire-level API.

**Swift and native apps.** Build `cargo build --release --locked -p spotify-player-bindings`. Link the resulting static or shared library and import the [C header](../../player_bindings/include/spotify_player.h). [The Swift example](../../examples/core_client.swift) demonstrates a complete request. The C API owns its storage and never accepts a caller pointer. Copy the request into the prepared buffer. Run once, copy the reply, then clear in a cleanup block. Keep the operation synchronous on one thread and do not interleave requests on that thread. Use a dedicated worker for larger collections. Storage release makes no promise of secure erasure.

**JavaScript and web apps.** Build the WebAssembly file and bundle it with [core.mjs](../../player_bindings/web/core.mjs). There are no npm dependencies. The caller supplies the bytes. The module requires no network, file system, clock or other host imports.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p spotify-player-bindings --target wasm32-unknown-unknown
```

```js
import { createPlayerCore } from './core.mjs'
const player = await createPlayerCore(wasmBytes)
const result = player.invoke({
  version: 1, id: 7,
  command: { op: 'preview', mode: 'archive', before: [], desired: [] }
})
if (result.error) throw new Error(result.error)
console.log(result.ok.value.add)
```

Use one instance per worker. The wrapper copies the response after any memory growth. A protocol error returns a structured reply. A transport failure throws. Use safe integer values in JavaScript and cap untrusted input before decoding. Treat these interfaces as trusted application components, with host-controlled resource limits.

## Live adapter

Build this fork's player with `cargo build --locked -p spotify_player`. The commands below use its existing authentication and account access. The last three change playback on the active device.

```sh
target/debug/spotify_player get key session
target/debug/spotify_player get key library
target/debug/spotify_player playback seek-to 90000
target/debug/spotify_player playback seek -10000
target/debug/spotify_player playback volume --offset -10
```

`session` yields a snapshot or JSON `null`. `library` yields the normalized liked tracks exposed by the upstream client. Some local and unavailable entries are omitted during upstream conversion. The projection omits some source fields and cannot serve as a lossless backup. Run the same build for the CLI and any existing daemon. The upstream loopback UDP protocol cannot guarantee complete, ordered delivery for large collections. Validate the entire response and never use an empty or incomplete read as an instruction to erase data.

### Boundary for future shells

| Owner | Responsibilities |
|---|---|
| Rust library | State projection, seek and volume bounds, sequencing, sleep intent, library rules, history totals, preview diffs and serialization |
| Spotify adapter | Map SDK data into core types, authenticate, execute commands and report observations |
| Desktop shell | Use the core in-process or own a bridge child, including timeout, backpressure, cancellation and shutdown |
| Mobile or browser host | Use the C ABI or the WebAssembly wrapper in a worker. Provide lifecycle and device services separately. |
| UI | Render immutable data, own focus, accessibility and animation. Keep account credentials outside the view model. |

The native Rust API is the primary contract. The wire schema is versioned separately. The Swift example and JavaScript wrapper both call the same offline code. Android still needs a host integration such as JNI. Cross-target checking of the Rust library does not establish app signing, rendering, OS audio integration or live account behavior.

### Data and timing

- `Snapshot` fields are `uri`, `title`, `artists`, `artwork`, `device_id`, `device_name`, `position_ms`, `duration_ms`, `playing`, `volume_percent`, `can_seek` and `can_set_volume`. Missing media, duration, progress, device ID and volume may be null. Disable unsupported controls.
- Allocate a local `Timeline` per account/session. Assign monotonic sequence numbers **before** starting each refresh. Pass the response and local monotonic arrival time to `observe`. Pass `None` when playback disappears. A late response cannot supersede a newer one. Playhead projection assumes normal speed and clamps to the known duration.
- Use `Timeline::position_at` locally for each animation frame. Refresh on device changes, seeks and reconnects. Consume fresh observations after commands. An accepted command is not evidence of completed playback.
- `SleepTimer` emits at most one pause intent when the host checks the deadline. Only the original device is eligible and it must still be playing. Cancel on account change. The host owns scheduling and decides whether to dispatch.
- `Track` carries `uri`, `title`, `artists`, optional `album`, `duration_ms` and `explicit`. For selection and sync, use `spotify:track:` followed by the 22-character alphanumeric ID. The library never guesses that two different URIs identify the same recording.

## Protocol v1

Each UTF-8 line contains `version` (1), a client-assigned `id` (unsigned 32-bit) and a `command` object. Payloads are capped at 32 MiB per request. For larger collections prefer the direct Rust API. Splitting a set without maintaining cross-batch ordering, counts and identity can invalidate a preview.

| Operation | Fields after `op` | Returned type and semantics |
|---|---|---|
| `project` | `state`, `elapsed_ms` | `position` in milliseconds, null for unknown progress |
| `seek` | `state`, `target` such as `{"absolute":90000}` or `{"relative":-10000}` | `seek_target` in milliseconds. Caps at duration minus 1 ms to avoid accidental skips. No device I/O. |
| `select` | `tracks`, optional `rules` | `selection` with original indices, filtered count, duplicate indices and count truncated by the limit |
| `preview` | `before` and `desired` arrays of URIs, `mode` of `archive` or `mirror` | `plan` with final order, additions, descending removal positions and whether a reorder is needed |
| `csv` | `tracks` | `csv` string with a six-column spreadsheet view, CRLF rows and guarded formula prefixes |
| `history` | `events` array of extended streaming history records | `history` with track totals, listened milliseconds and ignored record count |

Successful replies include `ok.type` and `ok.value`. Failures have a stable `error` key such as `invalid_request`, `frame_too_large`, `unsupported_version`, `invalid_track_uri`, `seek_unavailable` or `duration_unknown`. An unparseable frame has `id: null`. Unexpected command fields are rejected. A malformed request does not terminate the next one. The bridge is for local, trusted apps. It exposes no network port.

### Rules and sync semantics

`include_artists` and `exclude_artists` compare trimmed, names using Unicode lowercase conversion. Any credit may match and exclusions win. `title_contains` matches a substring. `min_ms` and `max_ms` include the endpoints. `exclude_explicit` removes flagged tracks. `deduplicate` retains the first remaining occurrence for each URI. All rules are optional and defaults preserve the original list.

Choose `order` from `original`, `title`, `artist`, `duration` and `spread_artists`. Spacing favors the largest remaining primary artist group and preserves order inside each group. The input order resolves ties. It is deterministic. `reverse` reverses the resulting sequence and `limit` applies last.

`archive` preserves every existing item in order and adds missing occurrences only. `mirror` makes the requested ordered multiset the target. `remove_indices` refer to the original input, in descending order. If `reorder` is true, applying additions and removals alone would leave a different order. Both operations only compute a preview. Future writers must verify authorization, source integrity and a current destination snapshot.

History reads `spotify_track_uri`, `ms_played` and optional `skipped`. It ignores extra fields, counts non-track records separately and preserves unknown skip status. Overlapping exports must be reconciled by the host before ingestion.

## Compatibility

The existing CLI, terminal UI and playback backend remain available. No Soloist component is included. Keep optional provider dependencies outside this crate. New required wire fields and changes to existing field semantics require a version bump. Run the [test matrix](../../.github/workflows/core.yml) before shipping a new interface.
