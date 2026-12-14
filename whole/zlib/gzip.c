#define _LARGEFILE64_SOURCE 1
#include "zlib.h"
#include <stdio.h>
#include <stdarg.h>
#include <string.h>

static int print_record(gzFile file,const char *format,...) {
    va_list args;
    va_start(args,format);
    int length=gzvprintf(file,format,args);
    va_end(args);
    return length;
}

int main(void) {
    for (int direct=0;direct<2;++direct) {
        gzFile file=gzopen64("stream.gz", direct ? "wbT" : "wb6");
        if (!file || gzbuffer(file,4093)!=0) return 1;
        for(int i=0;i<320;++i) {
            if (gzprintf(file,"%03d %0.3f %s ",i,i/17.0,"sample")<=0 ||
                print_record(file,"%ld\n",(long)i*233)<=0) return 2;
        }
        if(gzclose_w(file)!=Z_OK) return 3;
        FILE *raw=fopen("stream.gz","rb");
        if (!raw) return 4;
        int ch;
        while((ch=fgetc(raw))!=EOF) putchar(ch);
        fclose(raw);
        file=gzopen("stream.gz","rb");
        if (!file || gzdirect(file)!=direct) return 5;
        char buf[711];
        while(gzgets(file,buf,sizeof(buf))) fwrite(buf,1,strlen(buf),stdout);
        if(!gzeof(file)||gzrewind(file)!=0||gzseek64(file,155,SEEK_SET)!=155) return 6;
        if(gzfread(buf,3,201,file)!=201 || gztell(file)!=758) return 7;
        fwrite(buf,3,201,stdout);
        if (gzgetc(file)<0 || gzungetc('x',file)!='x' || gzgetc_(file)!='x' || gzclose(file)!=Z_OK) return 8;
    }
    return ferror(stdout)!=0;
}
