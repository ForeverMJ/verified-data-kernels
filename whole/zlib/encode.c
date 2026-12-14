#include "zlib.h"
#include <stdio.h>

extern const char deflate_copyright[];

int main(void) {
    if (fputs(deflate_copyright, stdout) == EOF) return 4;
    static unsigned char input[70001], output[503];
    for (unsigned i=0; i<sizeof(input); ++i) input[i]=(unsigned char)((i%997) ^ (i/151));
    const int windows[]={-15,15,31};
    for (unsigned w=0;w<3;++w) for(int level=0;level<=9;++level) {
        for (int strategy=0;strategy<=4;++strategy) {
            z_stream stream={0};
            if (deflateInit2(&stream,level,Z_DEFLATED,windows[w],8,strategy)!=Z_OK) return 1;
            size_t pos=0;
            int result;
            do {
                if (!stream.avail_in && pos<sizeof(input)) {
                    size_t length=sizeof(input)-pos;
                    if(length>1969) length=1969;
                    stream.next_in=input+pos;
                    stream.avail_in=(uInt)length;
                    pos+=length;
                }
                stream.next_out=output;
                stream.avail_out=sizeof(output);
                result=deflate(&stream,pos==sizeof(input)?Z_FINISH:Z_NO_FLUSH);
                if (result!=Z_OK && result!=Z_STREAM_END) return 2;
                unsigned long fields[]={stream.total_in,stream.total_out,stream.adler,stream.data_type};
                fwrite(fields,sizeof(fields),1,stdout);
                fwrite(output,1,sizeof(output)-stream.avail_out,stdout);
            } while(result!=Z_STREAM_END);
            if(deflateEnd(&stream)!=Z_OK) return 3;
        }
    }
    return ferror(stdout)!=0;
}
