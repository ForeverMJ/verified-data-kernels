#define LZ4F_STATIC_LINKING_ONLY
#include "lz4file.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    unsigned char input[200137], decoded[sizeof(input)];
    for (size_t i = 0; i < sizeof(input); ++i) input[i] = (unsigned char)((i % 4007) * (i / 131));
    for (int mode = 0; mode < 8; ++mode) {
        LZ4F_preferences_t prefs = {0};
        prefs.frameInfo.blockMode = (LZ4F_blockMode_t)(mode & 1);
        prefs.frameInfo.blockChecksumFlag = (LZ4F_blockChecksum_t)((mode >> 1) & 1);
        prefs.frameInfo.contentChecksumFlag = (LZ4F_contentChecksum_t)((mode >> 2) & 1);
        prefs.compressionLevel = mode;
        FILE *fp = tmpfile();
        LZ4_writeFile_t *writer;
        LZ4_readFile_t *reader;
        if (!fp || LZ4F_writeOpen(&writer, fp, &prefs)) return 1;
        for (size_t pos = 0; pos < sizeof(input);) {
            size_t n = sizeof(input)-pos;
            if (n > 10013) n = 10013;
            if (LZ4F_write(writer,input+pos,n) != n) return 2;
            pos += n;
        }
        if (LZ4F_writeClose(writer) || fseek(fp,0,SEEK_SET)) return 3;
        int ch;
        while ((ch=fgetc(fp)) != EOF) if (putchar(ch)==EOF) return 4;
        rewind(fp);
        if (LZ4F_readOpen(&reader,fp) || LZ4F_read(reader,decoded,sizeof(decoded))!=sizeof(decoded)) return 5;
        if (memcmp(input,decoded,sizeof(input)) || LZ4F_seek(reader,65509,SEEK_SET) || LZ4F_tell(reader)!=65509) return 6;
        if (LZ4F_read(reader,decoded,329) != 329 || memcmp(input+65509,decoded,329)) return 7;
        if (LZ4F_readClose(reader) || fclose(fp)) return 8;
    }
    return 0;
}
