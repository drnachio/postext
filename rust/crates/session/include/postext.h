/* Postext protocol 1. Opaque handles are local to the creating thread.
 * Source, font and publication bytes never need a file or terminator.
 * See the session README for the control schema and ownership rules. */
#ifndef POSTEXT_SESSION_H
#define POSTEXT_SESSION_H
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
enum px_result { PX_JSON = 0, PX_BINARY = 1, PX_FAILURE = 2, PX_INVALID = 3 };
uint32_t px_version(void);
uint32_t px_new(void);
uint32_t px_close(uint32_t handle);
uint8_t *px_prepare(uint32_t handle, uint32_t total_bytes);
uint32_t px_call(uint32_t handle, uint32_t header_bytes);
uint32_t px_len(uint32_t handle);
const uint8_t *px_data(uint32_t handle);
#ifdef __cplusplus
}
#endif
#endif
