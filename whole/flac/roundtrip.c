#include <FLAC/stream_encoder.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    FLAC__StreamEncoder *enc=FLAC__stream_encoder_new();
    unsigned level=(unsigned)atoi(argv[2]);
    if (!enc || !FLAC__stream_encoder_set_channels(enc,2) ||
        !FLAC__stream_encoder_set_bits_per_sample(enc,24) ||
        !FLAC__stream_encoder_set_sample_rate(enc,48000) ||
        !FLAC__stream_encoder_set_verify(enc,1) ||
        !FLAC__stream_encoder_set_compression_level(enc,level) ||
        FLAC__stream_encoder_init_file(enc,argv[1],NULL,NULL)!=FLAC__STREAM_ENCODER_INIT_STATUS_OK) return 2;
    int32_t pcm[256*2];
    uint32_t rng=23;
    for (unsigned block=0; block<240; ++block) {
        for (unsigned i=0; i<256; ++i) {
            unsigned n=block*256+i;
            rng=rng*1664525u+1013904223u;
            int32_t sample=block<48 ? 0 : block<120 ? (int32_t)(n*n%100003u)-50001 :
                           block<180 ? (int32_t)((n%512)*4093)-1000000 : (int32_t)(rng>>10)-2097152;
            pcm[2*i]=sample;
            pcm[2*i+1]=sample/2+(int32_t)(i%5);
        }
        if (!FLAC__stream_encoder_process_interleaved(enc,pcm,256)) return 3;
    }
    if (!FLAC__stream_encoder_finish(enc)) return 4;
    FLAC__stream_encoder_delete(enc);
    return 0;
}
