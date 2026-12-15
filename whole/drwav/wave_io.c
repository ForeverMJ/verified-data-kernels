#include <dr_wav.h>
#include <stdint.h>
#include <fenv.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static void emit(const void *p,size_t n){if(n && fwrite(p,1,n,stdout)!=n)exit(2);}
/* Match the documented C parameter types on the pinned host ABI. */
static int check_fourcc(void) {
    unsigned checked=0;
    for (unsigned pos=0; pos<4; ++pos) {
        drwav_uint8 left[4]={'R','I','F','F'};
        char right[4]={'R','I','F','F'};
        for (unsigned a=0; a<256; ++a) {
            left[pos]=(drwav_uint8)a;
            for (unsigned b=0; b<256; ++b) {
                ((unsigned char *)right)[pos]=(unsigned char)b;
                drwav_bool32 expected=(int)left[pos]==(int)right[pos];
                drwav_bool32 actual=drwav_fourcc_equal(left,right);
                if (actual!=expected) {
                    fprintf(stderr,"drwav_fourcc_equal byte %u: left=%02x right=%02x expected=%u got=%u\n",
                            pos,a,b,(unsigned)expected,(unsigned)actual);
                    return 0;
                }
                ++checked;
            }
        }
    }
    fprintf(stderr,"fourccBytePairs=%u\n",checked);
    return 1;
}

static int write_size_environment(void) {
    drwav_data_format format = { drwav_container_w64, DR_WAVE_FORMAT_PCM, 1, 48000, 8 };
    const drwav_uint64 boundary = UINT64_C(1) << 53;
    const drwav_uint64 counts[] = { 0, 1, boundary - 1, boundary, boundary + 1, boundary + 3 };
    const int modes[] = { FE_TONEAREST, FE_DOWNWARD, FE_UPWARD, FE_TOWARDZERO };
    const unsigned widths[] = {8, 12};
    for (unsigned w = 0; w < sizeof(widths)/sizeof(widths[0]); ++w) {
        format.bitsPerSample = widths[w];
        for (unsigned m = 0; m < sizeof(modes)/sizeof(modes[0]); ++m) {
            for (unsigned preset = 0; preset < 2; ++preset) {
                for (unsigned i = 0; i < sizeof(counts)/sizeof(counts[0]); ++i) {
                    if (fesetround(modes[m]) || feclearexcept(FE_ALL_EXCEPT) ||
                        (preset && feraiseexcept(FE_DIVBYZERO))) return 11;
                    drwav_uint64 size = drwav_target_write_size_bytes(&format, counts[i], NULL, 0);
                    int flags = fetestexcept(FE_ALL_EXCEPT);
                    int after = fegetround();
                    printf("drwav_target_write_size_bytes mode=%d frames=%llu preset=%u size=%llu flags=%d after=%d bits=%u\n",
                           modes[m], (unsigned long long)counts[i], preset, (unsigned long long)size, flags, after, format.bitsPerSample);
                }
            }
        }
    }
    return 0;
}

/* Count a padded seven-byte inst chunk and an odd/even custom RIFF chunk. */
static int check_metadata_sizes(void) {
    unsigned checked = 0;
    drwav_uint8 payload[] = {1, 2, 3, 4};
    drwav_metadata metadata[2] = {0};
    metadata[0].type = drwav_metadata_type_inst;
    metadata[1].type = drwav_metadata_type_unknown;
    memcpy(metadata[1].data.unknown.id, "xtra", 4);
    metadata[1].data.unknown.chunkLocation = drwav_metadata_location_top_level;
    metadata[1].data.unknown.pData = payload;

    const drwav_container containers[] = {drwav_container_riff, drwav_container_rf64, drwav_container_w64};
    for (unsigned c = 0; c < 3; ++c) {
        drwav_data_format format = {containers[c], DR_WAVE_FORMAT_PCM, 1, 48000, 8};
        for (unsigned bytes = 1; bytes <= sizeof(payload); ++bytes) {
            metadata[1].data.unknown.dataSizeInBytes = bytes;
            for (unsigned count = 0; count <= 2; ++count) {
                unsigned extra = (count >= 1 ? 16 : 0) + (count == 2 ? 8 + bytes + bytes % 2 : 0);
                unsigned header = containers[c] == drwav_container_rf64 ? 72 : 36;
                drwav_uint64 boundary = (drwav_uint64)UINT32_MAX - header - extra;
                const drwav_uint64 frames[] = {0, 1, boundary-2, boundary-1, boundary, boundary+1};
                for (unsigned i = 0; i < sizeof(frames)/sizeof(frames[0]); ++i) {
                    drwav_uint64 n = frames[i];
                    drwav_uint64 chunk = header + extra + n + n % 2;
                    drwav_uint64 expected = containers[c] == drwav_container_w64
                        ? 104 + n + n % 8 : 8 + (chunk > UINT32_MAX ? (drwav_uint64)UINT32_MAX : chunk);
                    drwav_uint64 actual = drwav_target_write_size_bytes(&format, n, metadata, count);
                    if (actual != expected) {
                        fprintf(stderr, "drwav_target_write_size_bytes container=%u frames=%llu metadataCount=%u customBytes=%u expected=%llu actual=%llu\n",
                                (unsigned)containers[c], (unsigned long long)n, count, bytes,
                                (unsigned long long)expected, (unsigned long long)actual);
                        return 0;
                    }
                    ++checked;
                }
            }
        }
    }
    fprintf(stderr, "metadataSizeCases=%u\n", checked);
    return 1;
}

int main(int argc, char **argv){
    if (argc == 2 && strcmp(argv[1], "--write-size-env") == 0) return write_size_environment();
    if (argc == 2 && strcmp(argv[1], "--metadata-sizes") == 0) return check_metadata_sizes() ? 0 : 12;
    if (!check_metadata_sizes()) return 12;
    if (!check_fourcc()) return 9;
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
        /* Both outputs can designate the field being queried. The pinned C
           clears the output before reading the field. Restore it after observing. */
        drwav_uint64 length_before = reader.totalPCMFrameCount;
        drwav_uint64 cursor_before = reader.readCursorInPCMFrames;
        if (!length_before || !cursor_before) return 10;
        drwav_result length_rc = drwav_get_length_in_pcm_frames(&reader, &reader.totalPCMFrameCount);
        drwav_result cursor_rc = drwav_get_cursor_in_pcm_frames(&reader, &reader.readCursorInPCMFrames);
        if (length_rc != DRWAV_SUCCESS || cursor_rc != DRWAV_SUCCESS ||
            reader.totalPCMFrameCount != 0 || reader.readCursorInPCMFrames != 0) {
            fprintf(stderr, "aliased drwav frame queries: length=%llu cursor=%llu returns=%d,%d; expected zero fields and success\n",
                    (unsigned long long)reader.totalPCMFrameCount,
                    (unsigned long long)reader.readCursorInPCMFrames, (int)length_rc, (int)cursor_rc);
            return 10;
        }
        reader.totalPCMFrameCount = length_before;
        reader.readCursorInPCMFrames = cursor_before;
        if(drwav_uninit(&reader)!=DRWAV_SUCCESS)return 7;
        unsigned ch=0,rate=0;
        float *f=drwav_open_memory_and_read_pcm_frames_f32(encoded,encoded_size,&ch,&rate,&frames,NULL);
        if(!f || ch!=channels || rate!=44100 || frames!=515)return 8;
        emit(f,sizeof(float)*ch*(size_t)frames);drwav_free(f,NULL);
        drwav_free(encoded,NULL);
    }
    return 0;
}
