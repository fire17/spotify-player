#ifndef SPOTIFY_PLAYER_CORE_V1_H
#define SPOTIFY_PLAYER_CORE_V1_H
#include <stdint.h>
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif

/* Complete each call synchronously on a single thread. Do not interleave calls.
 * 1. Prepare 1 to 33554432 bytes. NULL indicates an invalid length.
 * 2. Copy exactly that many UTF-8 JSON bytes to the returned buffer (no NUL).
 * 3. Run once. The input pointer expires. Zero indicates a transport error.
 * 4. Copy exactly the returned length from output, including any JSON error.
 * 5. Clear even on failure. Never free pointers yourself. Preparing, running or
 *    clearing another call invalidates all pointers from the preceding call. */
uint8_t *spotify_player_v1_prepare(size_t length);
size_t spotify_player_v1_run(void);
const uint8_t *spotify_player_v1_output(void);
void spotify_player_v1_clear(void);

#ifdef __cplusplus
}
#endif
#endif
