#include "stb_image.h"
#include <stdio.h>
int main(int argc,char **argv) {
    for(int i=1;i<argc;++i) {
        stbi_info_res info=stbi_info2(argv[i]);
        if (!info.type || info.x<=0 || info.y<=0) {
            fprintf(stderr, "stbi_info2 failed for %s (type=%d, x=%d, y=%d)\n",
                    argv[i], info.type, info.x, info.y);
            return 1;
        }
        fwrite(&info,sizeof(info),1,stdout);
        for(int channels=1;channels<=4;++channels) {
            for(int mode=0;mode<3;++mode) {
                int x=0,y=0,n=0;
                void *data= mode==0 ? (void*)stbi_load(argv[i],&x,&y,&n,channels) :
                            mode==1 ? (void*)stbi_load_16(argv[i],&x,&y,&n,channels) :
                                      (void*)stbi_loadf(argv[i],&x,&y,&n,channels);
                if(!data || x!=info.x || y!=info.y || n!=info.comp) {
                    fprintf(stderr,"decode failed %s mode %d channels %d\n",argv[i],mode,channels);
                    return 2;
                }
                fwrite(data,1,(size_t)x*y*channels*(1u<<mode),stdout);
                stbi_image_free(data);
            }
        }
    }
    return ferror(stdout)!=0;
}
