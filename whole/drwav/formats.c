#include <sndfile.h>
#include <stdio.h>

int main(void) {
    const int formats[] = {SF_FORMAT_ULAW, SF_FORMAT_ALAW, SF_FORMAT_IMA_ADPCM,
                           SF_FORMAT_MS_ADPCM, SF_FORMAT_FLOAT, SF_FORMAT_DOUBLE};
    short pcm[12001];
    for (unsigned i = 0; i < 12001; ++i) pcm[i] = (short)(i * 7301u);
    for (unsigned i = 0; i < sizeof(formats)/sizeof(formats[0]); ++i) {
        SF_INFO info = {0};
        char name[64];
        snprintf(name, sizeof(name), "codec-%x.wav", formats[i]);
        info.channels = 1;
        info.samplerate = 16000;
        info.format = SF_FORMAT_WAV | formats[i];
        SNDFILE *file = sf_open(name, SFM_WRITE, &info);
        if (!file || sf_writef_short(file, pcm, 12001) != 12001 || sf_close(file)) return 1;
    }
    return 0;
}
