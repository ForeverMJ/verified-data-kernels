#include <dr_wav.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static void emit(const void *p,size_t n){if(n && fwrite(p,1,n,stdout)!=n)exit(2);}
int main(void){
    int16_t samples[1030];
    for(size_t i=0;i<1030;i++)samples[i]=(int16_t)(i*3937-2942);
    const drwav_container containers[]={drwav_container_riff,drwav_container_w64,drwav_container_rf64};
    for(unsigned ci=0;ci<3;ci++)for(unsigned channels=1;channels<=2;channels++){
        drwav_data_format fmt={containers[ci],DR_WAVE_FORMAT_PCM,channels,44100,16};
        void *encoded=NULL;
        size_t encoded_size=0;
        drwav writer={0},reader={0};
        if(!drwav_init_memory_write(&writer,&encoded,&encoded_size,&fmt,NULL))return 1;
        if(drwav_write_pcm_frames(&writer,100,samples)!=100 ||
           drwav_write_pcm_frames(&writer,415,samples+100*channels)!=415 ||
           drwav_uninit(&writer)!=DRWAV_SUCCESS)return 2;
        emit(encoded,encoded_size);
        if(!drwav_init_memory(&reader,encoded,encoded_size,NULL))return 3;
        if(reader.container!=containers[ci] || reader.channels!=channels ||
           reader.sampleRate!=44100 || reader.totalPCMFrameCount!=515)return 4;
        drwav_uint64 frames=0;
        if(drwav_get_length_in_pcm_frames(&reader,&frames)!=DRWAV_SUCCESS || frames!=515)return 5;
        for(unsigned pos=0;pos<515;pos+=31){
            int16_t out[2]={0};
            if(!drwav_seek_to_pcm_frame(&reader,pos) ||
               drwav_read_pcm_frames_s16(&reader,1,out)!=1 || memcmp(out,samples+pos*channels,2*channels))return 6;
            emit(out,2*channels);
        }
        if(drwav_uninit(&reader)!=DRWAV_SUCCESS)return 7;
        unsigned ch=0,rate=0;
        float *f=drwav_open_memory_and_read_pcm_frames_f32(encoded,encoded_size,&ch,&rate,&frames,NULL);
        if(!f || ch!=channels || rate!=44100 || frames!=515)return 8;
        emit(f,sizeof(float)*ch*(size_t)frames);drwav_free(f,NULL);
        drwav_free(encoded,NULL);
    }
    return 0;
}
