// Build the release Wasm module first. Run from the workspace root with Node.
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { performance } from 'node:perf_hooks'
import { createPlayerCore } from '../../player_bindings/web/core.mjs'
const wasm = await readFile(process.argv[2] ?? 'target/wasm32-unknown-unknown/release/spotify_player_bindings.wasm')
const player = await createPlayerCore(wasm)

const state = {
  uri: 'spotify:track:0000000000000000000001', title: 'Example',
  artists: ['Example artist'], device_name: 'Office', playing: true,
  position_ms: 31000, duration_ms: 180000, can_seek: true, can_set_volume: true
}
const project = { version: 1, id: 1, command: { op: 'project', state, elapsed_ms: 42 } }
const tracks = Array.from({length: 50000}, (_, i) => ({
  uri: 'spotify:track:' + String(i).padStart(22, '0'), title: 'Test ' + i,
  artists: ['Artist ' + i % 500], album: null, duration_ms: 180000, explicit: false
}))
const select = {version: 1, id: 2, command: {op: 'select', tracks,
  rules: {deduplicate: true, order: 'spread_artists'}}}

function measure(request, samples, check) {
  check(player.invoke(request).ok.value)
  const times = []
  for (let i = 0; i < samples; i++) {
    const start = performance.now()
    const response = player.invoke(request)
    times.push(performance.now() - start)
    check(response.ok.value)
  }
  times.sort((a, b) => a - b)
  const percentile = q => times[Math.ceil(q * samples) - 1].toFixed(4)
  return {samples, median_ms: percentile(0.5), p95_ms: percentile(0.95), max_ms: percentile(1)}
}
console.log('project', measure(project, 10000, v => assert.equal(v, 31042)))
console.log('select 50k', measure(select, 11, v => {
  assert.equal(v.indices.length, 50000)
  assert.deepEqual(v.indices.slice(0, 4), [0,1,2,3])
  assert.equal(v.indices[49999], 49999)
}))
