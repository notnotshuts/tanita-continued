/* Compile against the reference LZMA SDK. Reads a synthetic payload on stdin. */
#include <stdio.h>
#include <stdlib.h>
#include <lzma/LzmaEnc.h>

static void *allocate(void *ctx, size_t size) { (void)ctx; return malloc(size); }
static void release(void *ctx, void *ptr) { (void)ctx; free(ptr); }

int main(void) {
    ISzAlloc alloc = {allocate, release};
    CLzmaEncProps props;
    unsigned char input[4096], output[8192] = {0};
    SizeT count = fread(input, 1, sizeof input, stdin);
    SizeT size = sizeof output - 6, properties = 5;
    LzmaEncProps_Init(&props);
    props.level = 9;
    props.dictSize = 1 << 24;
    if (count != 32 || LzmaEncode(output + 6, &size, input, count,
            &props, output + 1, &properties, 0, NULL, &alloc, &alloc) != SZ_OK)
        return 1;
    return fwrite(output, 1, size + 6, stdout) == size + 6 ? 0 : 1;
}
