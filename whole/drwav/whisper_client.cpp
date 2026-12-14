#include "common.h"
#include <cstdio>
#include <string>
#include <vector>

int main(int argc,char **argv) {
    if(argc!=3)return 2;
    std::vector<float> mono;
    std::vector<std::vector<float>> stereo;
    if(!read_wav(argv[1],mono,stereo,std::string(argv[2])=="stereo"))return 1;
    if(mono.empty())return 2;
    for (const auto *channel : {&mono,stereo.empty()?nullptr:&stereo[0],stereo.empty()?nullptr:&stereo[1]}) {
        if(channel && std::fwrite(channel->data(),sizeof(float),channel->size(),stdout)!=channel->size())return 3;
    }
    return 0;
}
