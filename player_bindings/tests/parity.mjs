// Usage: node player_bindings/tests/parity.mjs module.wasm bridge [swift-client]
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createPlayerCore } from '../web/core.mjs';

const [modulePath, ...clients] = process.argv.slice(2);
assert.ok(modulePath && clients.length, 'supply a Wasm file and native client');
const wasm = readFileSync(modulePath);
assert.deepEqual(WebAssembly.Module.imports(new WebAssembly.Module(wasm)), []);
const core = await createPlayerCore(wasm);
const uri = (i) => 'spotify:track:' + String(i).padStart(22, '0');
const item = {
  title: 'דוגמה 🎧\n"Example"', uri: uri(1), artists: ['First', 'Second'],
  album: null, duration_ms: 90000, explicit: false,
};
const state = {
  artists: item.artists, device_name: 'Office', playing: true,
  position_ms: 20000, duration_ms: item.duration_ms,
  can_seek: true, can_set_volume: false,
};
const tracks = Array.from({ length: 2400 }, (_, i) => ({ ...item, uri: uri(i % 2187) }));
const inputs = [
  { op: 'project', state, elapsed_ms: 90000 },
  { op: 'seek', state, target: { relative: -25000 } },
  { op: 'seek', state: { ...state, can_seek: false }, target: { absolute: 10 } },
  { op: 'csv', tracks: [item] },
  { op: 'select', tracks, rules: { deduplicate: true, order: 'spread_artists' } },
  { op: 'history', events: [{ spotify_track_uri: uri(1), ms_played: 1000, skipped: false }] },
  { op: 'preview', mode: 'mirror', before: [uri(1), uri(1)], desired: [uri(1)] },
  { op: 'preview', mode: 'archive', before: [], desired: ['bad-uri'] },
  { op: 'project', state, elapsed_ms: 1, unknown_field: true },
  { op: 'csv', tracks: [] },
  { op: 'project', state, elapsed_ms: 1700 },
].map((command, i) => ({ version: i === 9 ? 2 : 1, id: i, command }));

const result = inputs.map(core.invoke);
assert.equal(result[0].ok.value, 90000);
assert.equal(result[1].ok.value, 0);
assert.equal(result[2].error, 'seek_unavailable');
assert.match(result[3].ok.value, /דוגמה 🎧/);
assert.equal(result[4].ok.value.indices.length, 2187);
assert.equal(result[5].ok.value.ms_played, 1000);
assert.deepEqual(result[6].ok.value.remove_indices, [1]);
assert.equal(result[7].error, 'invalid_track_uri');
assert.equal(result[8].error, 'invalid_request');
assert.equal(result[9].error, 'unsupported_version');
assert.equal(result[10].ok.value, 21700);

const input = inputs.map((request) => JSON.stringify(request)).join('\n') + '\n';
for (const client of clients) {
  const { status, error, stderr, stdout } = spawnSync(client, [], {
    input, encoding: 'utf-8', timeout: 15000,
  });
  assert.ifError(error);
  assert.equal(status, 0, stderr);
  const replies = stdout.trimEnd().split('\n').map((line) => JSON.parse(line));
  assert.deepEqual(replies, result);
}
console.log('Matched', inputs.length, 'Wasm responses against', clients.length, 'native clients.');
