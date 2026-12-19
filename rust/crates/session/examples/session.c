/* An application supplies the archive bytes. Only this demonstration's
 * main function touches files. The engine is linked into this process. */
#include "postext.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int request(uint32_t handle, const char *control, const uint8_t *input,
                   size_t length, enum px_result expected) {
    size_t count = strlen(control);
    if (count > UINT32_MAX || length > UINT32_MAX - count) return 0;
    uint8_t *p = px_prepare(handle, (uint32_t)(count + length));
    if (!p) return 0;
    memcpy(p, control, count);
    if (length) memcpy(p + count, input, length);
    uint32_t status = px_call(handle, (uint32_t)count);
    if (status == PX_FAILURE) {
        fwrite(px_data(handle), 1, px_len(handle), stderr);
        fputc('\n', stderr);
    }
    return status == (uint32_t)expected;
}

static int compose(const uint8_t *book, size_t length) {
    if (px_version() != 1) return 0;
    uint32_t handle = px_new();
    if (handle == 0) return 0;
    int success = request(handle, "{\"op\":\"open\",\"kind\":\"bundle\"}", book, length, PX_JSON)
               && request(handle, "{\"op\":\"compose\"}", NULL, 0, PX_JSON);
    if (success) {
        fwrite(px_data(handle), 1, px_len(handle), stdout);
        fputc('\n', stdout);
        success = request(handle, "{\"op\":\"page\",\"page\":0}", NULL, 0, PX_JSON)
               && request(handle, "{\"op\":\"export\",\"format\":\"epub\"}", NULL, 0, PX_BINARY)
               && px_len(handle) >= 4 && !memcmp(px_data(handle), "PK\003\004", 4);
    }
    return px_close(handle) && success;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    FILE *f = fopen(argv[1], "rb");
    if (!f) return 2;
    if (fseek(f, 0, SEEK_END)) { fclose(f); return 2; }
    long size = ftell(f);
    if (size <= 0 || (unsigned long)size > UINT32_MAX) { fclose(f); return 2; }
    rewind(f);
    uint8_t *bytes = malloc((size_t)size);
    int ok = bytes && fread(bytes, 1, (size_t)size, f) == (size_t)size;
    fclose(f);
    if (ok) ok = compose(bytes, (size_t)size);
    free(bytes);
    return ok ? 0 : 1;
}
