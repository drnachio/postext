/* Give the empty pools of glibc back to the system at a signal, to tell them
 * from memory in use. For session-cancel.mjs --trim:
 *   cc -shared -fPIC -o trim.so rust/migration/trim.c
 *   LD_PRELOAD=$PWD/trim.so node ... --trim
 * The main thread is idle when the signal comes. This is for tests only. */
#include <malloc.h>
#include <signal.h>

static void trim(int signal) {
  (void)signal;
  malloc_trim(0);
}

__attribute__((constructor)) static void install(void) { signal(SIGUSR2, trim); }
