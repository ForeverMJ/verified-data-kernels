#include "zlib.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    for (int i=1;i<argc;++i) {
        FILE *f=fopen(argv[i],"rb");
        if (!f) return 1;
        const char *name=strrchr(argv[i],'/');
        int bits=atoi(name ? name+1 : argv[i]);
        unsigned char input[4093],out[1777];
        z_stream stream={0};
        if (inflateInit2(&stream,bits)!=Z_OK) return 2;
        int status;
        do {
            if (stream.avail_in==0) {
                stream.avail_in=(uInt)fread(input,1,sizeof(input),f);
                stream.next_in=input;
            }
            stream.avail_out=sizeof(out);
            stream.next_out=out;
            status=inflate(&stream,Z_NO_FLUSH);
            if (status!=Z_OK && status!=Z_STREAM_END) return 3;
            fwrite(out,1,sizeof(out)-stream.avail_out,stdout);
            unsigned long fields[]={stream.total_in,stream.total_out,stream.adler,(unsigned long)stream.data_type};
            fwrite(fields,sizeof(fields),1,stdout);
        } while(status!=Z_STREAM_END);
        if (inflateEnd(&stream)!=Z_OK || fclose(f)) return 4;
    }
    return ferror(stdout)!=0;
}
