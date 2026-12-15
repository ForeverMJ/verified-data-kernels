#include "common.h"
#include <cstdio>
#include <dlfcn.h>
#include <string>
#include <sys/stat.h>
#include <vector>

int main(int argc,char **argv) {
    if(argc!=3 && argc!=4)return 2;
    if (argc == 4) {
        struct stat expected{};
        if (stat(argv[3], &expected)) return 4;
        for (const char *name : {"drwav_init_file", "drwav_init_memory", "drwav_read_pcm_frames_s16", "drwav_uninit"}) {
            Dl_info info{};
            struct stat actual{};
            void *entry = dlsym(RTLD_DEFAULT, name);
            if (!entry || !dladdr(entry, &info) || stat(info.dli_fname, &actual) ||
                expected.st_dev != actual.st_dev || expected.st_ino != actual.st_ino) {
                std::fprintf(stderr, "unexpected provider for %s\n", name);
                return 4;
            }
        }
    }
    std::vector<float> mono;
    std::vector<std::vector<float>> stereo;
    if(!read_wav(argv[1],mono,stereo,std::string(argv[2])=="stereo"))return 1;
    if(mono.empty())return 2;
    for (const auto *channel : {&mono,stereo.empty()?nullptr:&stereo[0],stereo.empty()?nullptr:&stereo[1]}) {
        if(channel && std::fwrite(channel->data(),sizeof(float),channel->size(),stdout)!=channel->size())return 3;
    }
    return 0;
}
