# Verification and release gates

## Local evidence · 26 December 2026

Test host was Apple Silicon macOS with Rust 1.101.0. Test tracks, event data and device responses were generated. No Spotify account, music stream, credential import or Soloist installation was used. See [the hosted run for the implementation](https://github.com/fire17/spotify-player/actions/runs/51928345575) and [the test matrix](../../.github/workflows/core.yml).

| Area | Gate | Local result |
|---|---|---|
| Core | All behavioral tests and bridge recovery pass | 10 behavior and 2 bridge tests passed |
| Bindings | Reject missing or oversized requests, release buffers and isolate threads | 2 tests passed |
| Player | No regressions in the minimal player | All 62 tests passed with default features off, including the CLI and SDK conversion tests. The linked test executable was run directly after the disk guard interrupted Cargo. |
| Player with optional features | Audio backend, media control, image, notify and fuzzy search enabled | All 71 tests passed through Cargo. This includes tests also present in the minimal configuration. |
| Interoperability | Structurally equal JSON across all clients, including denied and invalid requests | 11 of 11 cases matched across the Swift executable, bridge and JavaScript running WebAssembly under Node. The Python example passed independently. |
| Platform reach | Rust library type-checks on every target listed below | Passed for iOS, Android, Windows, Linux and WebAssembly. Native execution covered macOS. WebAssembly executed in Node. |
| Quality | Formatting and strict Clippy | Passed for core and bindings including tests, the minimal player, and the feature-enabled player. Rust flagged a future incompatibility in the upstream dependency `block 0.1.6`. |
| Large collection | Median under 250 ms for selection plus an archive preview with 50,000 tracks in release mode | Median 16.10 ms, maximum 17.68 ms over 11 samples. Excludes parsing, networking, rendering and file I/O. |
| Input handling | Reject requests above 32 MiB, then parse the next frame | Oversized frame recovery passed. The input limit does not cap heap or output size. Keep bulk work off UI threads. |

The local core, bindings and feature-enabled player suites cover **85 passing tests** in total. The 62 minimal-player tests are a separate configuration. The [Linux player job](https://github.com/fire17/spotify-player/actions/runs/51928345575/job/160551443492) also passed both configurations and strict Clippy. The hosted Windows and Linux core suites passed, as did the [cross-target job](https://github.com/fire17/spotify-player/actions/runs/51928345575/job/160551443847) for the core and bindings. Local Apple Silicon results are independent of hosted macOS runner availability.

Hardware playback, mobile app integration, live account behavior and network reliability remain unverified here.

## WebAssembly timings

[The measurement script](measure.mjs) times complete synchronous calls from JavaScript, including JSON encoding, WebAssembly execution and reply decoding. It checks each reply after timing and excludes setup and one warm-up call. Three runs on Node 26.5.0 used the same module. System load varied while compiling the player.

| Operation | Calls per run | Observed in the three runs |
|---|---:|---|
| Project the current position | 10,000 | 95th percentiles of 0.0079, 0.0068 and 0.0050 ms |
| Select 50,000 tracks with artist spacing and deduplication | 11 | Medians of 83.18, 118.68 and 67.89 ms. The slowest individual sample was 852.17 ms under build load. |

These are local measurements. The native benchmark includes an archive preview and excludes serialization, so it measures a different workload. Keep large operations in a worker. Render progress locally between provider observations and reject stale responses.

## Reproduce

Start at the workspace root. The player may require platform packages such as ALSA, D-Bus, OpenSSL and XCB development headers on Linux. The core and bindings have no audio stack dependency. Keep the lockfile and use the stable Rust toolchain.

```sh
cargo fmt --all -- --check
cargo clippy --locked -p spotify-player-core -p spotify-player-bindings --all-targets -- -D warnings
cargo test --locked -p spotify-player-core -p spotify-player-bindings
cargo run --release --locked -p spotify-player-core --example budget
cargo test --locked -p spotify_player --no-default-features
cargo clippy --locked -p spotify_player --no-default-features --tests -- -D warnings
cargo clippy --locked -p spotify_player --no-default-features -- -D warnings
features=rodio-backend,media-control,image,notify,fzf
cargo test --locked -p spotify_player --no-default-features --features "$features"
cargo clippy --locked -p spotify_player --no-default-features --features "$features" -- -D warnings
```

Cross-target library checks require only the corresponding Rust standard libraries.

```sh
for target in aarch64-apple-ios aarch64-linux-android wasm32-unknown-unknown x86_64-pc-windows-msvc x86_64-unknown-linux-gnu
do
  rustup target add "$target"
  cargo check --locked --lib -p spotify-player-core --target "$target"
done
```

Build and compare real clients on macOS with Swift, Node and Python 3 installed.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p spotify-player-core -p spotify-player-bindings
cargo build --locked --release -p spotify-player-bindings --target wasm32-unknown-unknown
node docs/core/measure.mjs
swiftc -import-objc-header player_bindings/include/spotify_player.h examples/core_client.swift target/release/libspotify_player_bindings.a -o target/release/core-swift
node player_bindings/tests/parity.mjs target/wasm32-unknown-unknown/release/spotify_player_bindings.wasm target/release/spotify-player-bridge target/release/core-swift
python3 examples/core_client.py target/release/spotify-player-bridge
```

## Before live rollout

1. **Data integrity.** Replace or bypass legacy bulk UDP delivery. Require complete snapshots, account isolation and cancellation. Verify partial reads never produce a destructive plan.
2. **Playback.** Check restricted devices, progress after seek, pauses, transfers, reconnects, rate limits and revoked access. A successful command must be reconciled with observed device state. Measure latency separately for local processing and Spotify response time.
3. **Writes.** Keep sync in preview mode until tests cover concurrent edits, authorization, duplicate occurrences, interruption between batches, stale destination versions and recovery. Require zero unintended writes in fault tests.
4. **Hosts.** Test background and foreground transitions, accessibility, bounded memory, cancellation, battery impact and frame pacing on target hardware. Re-run the parity suite on every new binding and version any breaking wire change.
5. **Privacy.** Keep credentials out of core types, fixtures, diagnostics and snapshots. Confirm that clearing a session removes its state before loading a different profile. Keep data export opt-in.

The [feature audit](gaps.md) tracks remaining product work and the next check for each capability.
