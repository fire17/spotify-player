# Spotify Player · Feature comparison

**26 December 2026** · Baseline [aome510/spotify-player at 9bf5323](https://github.com/aome510/spotify-player/tree/9bf5323bfaa16518af96d9e51b4f525664c0d03b) · [Fork](https://github.com/fire17/spotify-player)

## Decision

Keep the existing Rust player and Spotify sign-in. Extract reusable behavior into a small library that runs offline. Let the existing client own account access and playback. This puts controls, selection rules, history totals and previews within reach of other apps while keeping UI decisions open. Build a capability-aware session interface before writing a new client. Treat actual account writes as a separate release gate.

**88 feature groups across eight projects.** The review found 8 present, 31 partial, 16 with new core logic, 27 open, 5 to adapt and 1 deferred. There is no aggregate parity percentage because each group has a different scope.

**How to read this audit.** Each section compares the reference project's documented behavior at a pinned commit to code in the upstream player. The last column defines an observable acceptance test or the next missing piece. A row marked *Core* covers a specific local implementation in this fork. It does not imply a delivered graphical interface or verified account operation. Reference projects were reviewed through their documentation, without running untrusted clients against an account.

| Status | Meaning |
|---|---|
| Present | The upstream player implements the main behavior. Regression tests still matter. |
| Partial | Upstream has a narrower version, often in one interface only. |
| Core | This branch implements reusable logic for the capability. See the stated remaining work. |
| Open | No equivalent identified in the reviewed code. |
| Adapt | Deliver the user benefit through a different integration boundary. |
| Later | Explicitly excluded from this iteration. |

### 1. Spicetify · extension platform

[Reference S1](https://github.com/spicetify/cli/tree/b86c277d1bbd51ef6dfedd0eba7d4287943bb3ce) · LGPL-2.1 · Compare [themes](../../spotify_player/src/config/theme.rs), [keymaps](../../spotify_player/src/config/keymap.rs) and [commands](../../spotify_player/src/command.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S1.01 | Colors and themes | Present | TOML themes and runtime picker. Verify switching preserves the selected item. |
| S1.02 | Layout and styling | Partial | Terminal layouts exist. Publish semantic color, typography, density and motion tokens for native apps. |
| S1.03 | Custom actions | Partial | Configurable keymaps and player event hooks exist. Include typed parameters, capability checks and cancellation. |
| S1.04 | Extensions | Open | Register a permission-scoped command provider. A failed extension must leave transport usable. |
| S1.05 | Custom app views | Open | Add a view manifest and navigation contract. Test unloading a view during playback. |
| S1.06 | Marketplace and updates | Open | Show provenance, permissions and version compatibility. Verify rollback and removal without orphan state. |
| S1.07 | Desktop client injection | Adapt | Prefer extensions of this player. Keep the installed Spotify client and credentials untouched. |

### 2. Sort-Play · library intelligence

[Reference S2](https://github.com/hoeci/sort-play/tree/443f5cf13ddf58b9d2d0e9259a95bdf23cc5ab16) · MIT · Compare [track model](../../spotify_player/src/state/model.rs), [queue](../../spotify_player/src/state/queue.rs), [library core](../../player_core/src/library.rs) and [client](../../spotify_player/src/client/mod.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S2.01 | Sort by name, artist, album, date and duration | Present | Terminal table supports these and reversal. Expose album and date sorts to app callers. |
| S2.02 | Filter by artist, words, explicit flag and duration | Core | Match any credited artist with exclusion precedence, title substring and inclusive time bounds. Add whole words and saved presets. |
| S2.03 | Exact duplicate review | Core | Optional first-URI retention with original duplicate indices. Provide comparison and keep-choice UI. |
| S2.04 | Duplicate recordings across releases | Open | Use available ISRC and duration evidence. Flag uncertain live, remix and remaster pairs for human review. |
| S2.05 | Liked, unliked, followed and unavailable filters | Partial | Saved tracks and followed artists exist. Record unavailable items before conversion filters discard them. |
| S2.06 | Original release dates and release types | Partial | Album release metadata exists. Keep date precision and provenance during aggregation. |
| S2.07 | Play counts and personal scrobbles | Partial | Local history totals in this branch. Separate user counts from global popularity and external scrobbles. |
| S2.08 | BPM, key, energy and audio attributes | Open | Model missing attributes explicitly. Only enable filters backed by an available, permitted source. |
| S2.09 | Extra columns and metadata menus | Partial | Context actions and track tables exist. Add configurable columns and keyboard-accessible previews. |
| S2.10 | Genre aggregation and blacklist | Open | Identify source and missing coverage. Bound consecutive skips and stop at end of eligible queue. |
| S2.11 | Full artist discography | Partial | Artist context includes albums and top tracks. Paginate all releases and resolve duplicate appearances. |
| S2.12 | Artist-aware order | Core | Deterministic primary-artist spacing with stable within-artist order. Add optional seeded randomization and collaborative artist IDs. |
| S2.13 | Energy and harmonic flow | Open | Score transitions only on available attributes. Preserve all items when metadata is sparse. |
| S2.14 | Personal top and recent mixes | Partial | Existing top and recent lists. Add time windows, exclusion rules, persistent recipes and regeneration. |
| S2.15 | New releases from followed artists | Open | Test a Friday schedule across time zones with album caps and release exclusions. |
| S2.16 | Discovery and neighbors | Partial | Seed radio and recommendation interleaving exist. Add never-heard artist profiles and optional Last.fm connectors. |
| S2.17 | Dynamic playlists | Core | Apply a rule set to combined ordered input. Remaining work includes named sources, persisted recipes and a scheduler. |
| S2.18 | Chart and playlist analysis | Partial | Duration and history aggregates are available. Expose distributions, concentration and missing-data counts. |
| S2.19 | Mood grid and interactive preview | Open | Run filters locally, cancel stale results and show the count before saving. |
| S2.20 | Natural-language rules | Adapt | Translate user text into reviewable local rules. No account action from generated text. |
| S2.21 | Local-file matching | Open | Present candidate matches and confidence. Leave ambiguous files unchanged. |
| S2.22 | Save, replace, append, merge and queue | Partial | Upstream edits and imports exist. Add a common preview and snapshot validation before writes. |

### 3. Spotifast · native playback and library

[Reference S3](https://github.com/crmne/spotifast/tree/2463f0208de7d80ff35203d95e1f795bebedb42a) · MIT · Compare [streaming](../../spotify_player/src/streaming.rs), [media controls](../../spotify_player/src/media_control.rs), [UI](../../spotify_player/src/ui) and [clock](../../player_core/src/playback.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S3.01 | Native Rust playback and Connect | Present | Existing backend and device transfer. Verify paired devices and interruption recovery on hardware. |
| S3.02 | Albums, playlists, podcasts and library | Present | Search, library and context routes exist. Check episode progress and unavailable tracks. |
| S3.03 | Liked songs by artist and queue-first actions | Partial | Likes, context navigation and queue append exist. Add artist subset and explicit play-next intent. |
| S3.04 | Reorderable queue and history | Partial | Custom queue batches and previous/next exist. Add reorder, undo and reconciliation after external changes. |
| S3.05 | Lyrics and fallback sources | Partial | Synced line following exists. Validate word timing and unavailable-provider fallback. |
| S3.06 | Tray, command palette and accessibility | Partial | Media keys, keymap and help exist. Later shells need focus restoration, screen-reader labels and reduced motion. |
| S3.07 | Equalizer and presets | Open | Add per-output DSP capability and safe bypass. Test with generated signals and compare output levels. |
| S3.08 | Visualizers | Partial | FFT bars exist for integrated playback. Add frame subscriptions, GPU adapters and idle throttling. |
| S3.09 | Skinnable mini player | Open | Share a state contract with the main shell. Independent window layout and appearance remain future UI work. |
| S3.10 | Local files and mixed playback | Open | Separate local URI resolution from catalog identity. Missing files must preserve queue order. |
| S3.11 | Sleep timer | Core | One-shot, monotonic and device-bound pause intent. Host scheduling and applying the pause remain open. |
| S3.12 | Cast groups, Sonos and output recovery | Partial | Connect device picker exists. Discover non-Connect routes separately and verify handoff before changing the active indicator. |
| S3.13 | Localization and themes | Partial | Bidirectional rendering and themes exist. Add message catalogs and RTL layout tests. |
| S3.14 | Soloist | Later | No integration, build dependency, onboarding, download or test in this iteration. |

### 4. Dotify · compact desktop controls

[Reference S4](https://github.com/bRaInT00T/Dotify/tree/e770d7f644340737f646da016145ca6854d147f7) · MIT · Compare [playback view](../../spotify_player/src/ui/playback.rs), [player state](../../spotify_player/src/state/player.rs) and [CLI adapter](../../spotify_player/src/cli/core.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S4.01 | Track, device, art and time | Core | Portable snapshot for tracks and episodes. Verify art changes and a disconnected device with a live session. |
| S4.02 | Scrubbing and clock | Core | Absolute and signed seek targets, duration limits and monotonic projection. Reconcile completed seeks with fresh device state. |
| S4.03 | Volume and mute | Core | Bounded volume arithmetic and existing TUI mute. Test muted and fixed-volume devices with app controls. |
| S4.04 | Ticker, pill, bar, card, art and column | Open | All six shell layouts should read one shared snapshot. Preserve context across layout switches. |
| S4.05 | Floating window, dimming and workspaces | Open | Persist geometry per display. Recover from unplugged screens without stealing focus. |
| S4.06 | Search, history and shortcuts | Partial | Search and recent tracks work in TUI. Add optional global shortcuts and compact results. |
| S4.07 | Local audio output selection | Open | Distinguish OS, Bluetooth and AirPlay routes from Spotify Connect devices. Handle permission denial gracefully. |
| S4.08 | Control signed-in Spotify Desktop | Adapt | Add an optional macOS backend through documented desktop automation. Keep the portable core free of platform APIs. |

### 5. Spogo · scripting and application control

[Reference S5](https://github.com/openclaw/spogo/tree/fcdda9001b920a7898d9b267dc5a2ab81b782248) · MIT · Compare [commands](../../spotify_player/src/cli/commands.rs), [request handling](../../spotify_player/src/cli/client.rs), [authentication](../../spotify_player/src/auth.rs) and [bridge](../../player_core/src/protocol.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S5.01 | Search and inspect | Partial | Multi-type search works. Expand direct show and episode inspection, market, locale and pagination. |
| S5.02 | Control by ID, URI or URL | Partial | ID/name resolution and clipboard links exist. Normalize supported Spotify identifiers before dispatch. Reject unrelated origins. |
| S5.03 | Device listing and transfer | Present | Connect accepts device ID or name. Test ambiguous names, inactive devices and timeout. |
| S5.04 | Queue get and add | Partial | CLI queue read and terminal enqueue exist. Add CLI enqueue and distinguish managed queue editing from provider limits. |
| S5.05 | Save, remove, follow and unfollow | Partial | Track likes and library actions exist. Expose idempotent desired-state operations by item type. |
| S5.06 | Machine-readable responses | Core | Versioned local JSON lines with correlation IDs, typed errors and payload limits. Live mutations still use the legacy CLI. |
| S5.07 | Watch playback | Partial | Upstream player hooks and a local sequence-aware timeline exist. Add a cancellable subscription that re-snapshots after reconnect. |
| S5.08 | Profile and auth lifecycle | Partial | OAuth, token cache and config folders exist. Add account isolation tests, redacted status and scoped logout. |
| S5.09 | Browser session extraction | Adapt | Keep official authorization and capability reporting. Do not import browser cookies or silently open a login from the offline core. |
| S5.10 | Timeouts, retries and diagnostics | Partial | Existing HTTP and socket handling. Return a typed retry deadline and uncertain mutation outcomes. Never blindly retry queue writes. |
| S5.11 | Shell completions and automation | Present | Existing completions and CLI. Test stable output and exit status without a TTY. |
| S5.12 | Multiple engines | Adapt | Provide an adapter interface with explicit capabilities. A no-playback backend must still support local library work. |

### 6. Your Spotify · listening history

[Reference S6](https://github.com/Yooooomi/your_spotify/tree/fdd81ef89119159eac375fa2422d83e1765cff5e) · GPL-3.0 · Compare [recent plays](../../spotify_player/src/client/mod.rs), [cache](../../spotify_player/src/state/data.rs) and [history](../../player_core/src/history.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S6.01 | Recent listening | Present | Recently played tracks are available upstream. This is a limited window and cannot reconstruct history. |
| S6.02 | Ongoing tracking | Open | Add opt-in, per-account collection with retained checkpoints. Reconnect after offline intervals without double counting. |
| S6.03 | Extended streaming history | Core | Reads track URI, milliseconds and optional skipped flag from supplied event arrays. Add streaming file ingestion and overlapping export detection. |
| S6.04 | Basic privacy export | Open | Resolve artist and title conservatively. Keep ambiguous matches separate from verified identities. |
| S6.05 | Ranked listening and skips | Core | Deterministic per-URI totals and unknown skip flags. Add album/artist views, date filters and timezone-aware day boundaries. |
| S6.06 | Historical analytics | Open | Chart active days, session intervals, cohorts and comparison periods using user-authorized data only. |
| S6.07 | Multiple profiles and sharing | Open | Start local and private. Test account switching, opt-in read-only sharing, expiration and deletion. |
| S6.08 | Import resilience | Partial | Unknown non-track rows are counted and private columns discarded. Add resumable imports, schema diagnostics and durable storage. |

### 7. SpotiSync · playlist automation

[Reference S7](https://github.com/bulletinmybeard/spotisync/tree/5e838eed752e3b20594ea616c87f92b7093a5f8e) · MIT · Compare [import engine](../../spotify_player/src/cli/client.rs) and [preview](../../player_core/src/library.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S7.01 | Import and sync playlists | Present | Upstream imports, forks and refreshes playlists. Regression-test existing saved import records. |
| S7.02 | Liked Songs as a source | Partial | Portable liked-track metadata can feed a preview. Add named linked destinations. |
| S7.03 | Mirror with duplicates and ordering | Core | Preview preserves duplicate counts, descending removal positions and order changes. Re-read the destination snapshot before any future apply. |
| S7.04 | Non-destructive archive | Core | Preview retains every old occurrence and appends only deficits. Verify the plan converges after one pass. |
| S7.05 | Configurable filtering | Partial | Core rules cover names, artists, duration and explicit content. Add bounded regex, local/episode policy and group inheritance. |
| S7.06 | Dry run and structured diff | Core | Produces additions, removals, final order and reorder indicator. The API cannot apply changes. |
| S7.07 | Group setup and status | Open | Validate cycles, repeated destinations, source visibility and permissions before scheduling. |
| S7.08 | Background schedule | Open | Persist next run and a lease per destination. Handle sleep, daylight saving time and already-running jobs. |
| S7.09 | Recovery and rollback | Open | Journal snapshot IDs and batches. Simulate a mid-write interruption and a competing edit before allowing resume. |

### 8. Exportify · portable library copies

[Reference S8](https://github.com/watsonbox/exportify/tree/d8eaeb92e7911a2bb626bdcb9d378b0cfe086c12) · MIT · Compare [get commands](../../spotify_player/src/cli/client.rs), [track projection](../../spotify_player/src/cli/core.rs) and [CSV exporter](../../player_core/src/library.rs).

| ID | Capability | Status | Evidence and next acceptance check |
|---|---|---|---|
| S8.01 | Liked Songs metadata | Core | Stable URI, title, credits, album, duration and explicit flag. Validate large libraries and apply a privacy review to output files. |
| S8.02 | CSV per collection | Core | Six quoted/typed columns, preserved duplicate order and protection for formula-like cells. Expand schema before claiming format parity. |
| S8.03 | Saved albums | Partial | Upstream exposes JSON. Add a separate album CSV and preserve added dates. |
| S8.04 | Export all and ZIP | Open | Deterministic safe filenames, manifest, checksums and per-collection retry. Preserve duplicate playlist names. |
| S8.05 | Searchable export subsets | Partial | Upstream search and core filters exist. Add cross-collection queries and export only selected results. |
| S8.06 | Optional metadata | Open | Use capability checks for genres, IDs, release details and audio attributes. A missing optional source must not fail a basic export. |
| S8.07 | Restore and portability | Open | Treat restore as an extension to CSV export. Require a lossless versioned archive, duplicate-aware preview and conflict-safe restore to a new playlist. |
| S8.08 | Large account handling | Open | Add checkpointed paging, bounded memory and retry deadlines. Test a library larger than the local protocol frame. |

## Work order and release gates

1. **Foundation.** Validate the core, adapter and wire format. Replace the existing unsequenced multi-datagram transfer for bulk application data. Add cancellation, version negotiation and typed errors before promising stable application APIs.
2. **Read-only account pilot.** Exercise exactly one account and isolated cache with consent. Measure missing tracks, private sessions, null device fields, connection loss and response timing. Reconcile queue and position updates without frequent full-library reads.
3. **Controlled writes.** Preview first. Require a destination, unchanged snapshot, permissions, bounded batches, reversible recovery and explicit write authorization. Never infer that an empty response means a playlist should be emptied.
4. **Portable feature services.** Add storage, streaming imports, scheduling, discovery, controlled extension interfaces and audio capabilities. Exercise independent mocks for missing scopes, offline mode and unsupported devices.
5. **App phase.** Bind the same tested behaviors to future shells. Verify keyboard, accessibility, display changes, lifecycle and battery use on actual devices. Choose UI technology after measuring the boundary.
6. **Later only.** Evaluate Soloist separately after the user requests it.

## Scope and evidence

The eight references above are feature comparators. No reference code or assets were imported. Backend restrictions and unavailable metadata are product constraints. An integration must surface missing capabilities honestly. [Spotify access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers), [Personal quota rules](https://developer.spotify.com/personal/documentation/web-api/concepts/rate-limits-personal) and [playlist changes](https://developer.spotify.com/personal/documentation/web-api/references/changes/december-2026) inform the acceptance checks. Personal API access and general public distribution are separate decisions.

Tests use generated metadata and simulated events. The comparison covers documented feature groups and implementation boundaries. It does not certify every plugin, every release or live feature parity.
