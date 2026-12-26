/** Instantiate one independent offline core per worker. Pass the bundled Wasm bytes. */
export async function createPlayerCore(bytes) {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const {
    memory,
    spotify_player_v1_prepare: prepare,
    spotify_player_v1_run: run,
    spotify_player_v1_output: output,
    spotify_player_v1_clear: clear,
  } = instance.exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder('utf-8', { fatal: true });
  const invoke = (request) => {
    const data = encoder.encode(JSON.stringify(request));
    if (!data.length || data.length > 32 * 1024 * 1024) {
      throw new RangeError('invalid_frame_size');
    }
    try {
      const ptr = prepare(data.length) >>> 0;
      if (!ptr) throw new Error('prepare_failed');
      new Uint8Array(memory.buffer, ptr, data.length).set(data);
      const length = run() >>> 0;
      const start = output() >>> 0;
      if (!start || !length) throw new Error('missing_reply');
      // Rust may have grown linear memory. Never reuse the input view here.
      const reply = new Uint8Array(memory.buffer, start, length);
      return JSON.parse(decoder.decode(reply));
    } finally {
      clear();
    }
  };
  return Object.freeze({ invoke });
}
