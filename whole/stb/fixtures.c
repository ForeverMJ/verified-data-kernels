#define STB_IMAGE_WRITE_IMPLEMENTATION
#include "stb_image_write.h"
int main(void) {
    unsigned char pixels[51*37*3];
    float hdr[51*37*3];
    for(unsigned i=0;i<sizeof(pixels);++i) {
        pixels[i]=(unsigned char)(i*71+i/9);
        hdr[i]=pixels[i]/53.0f;
    }
    return !(stbi_write_bmp("rgb.bmp",51,37,3,pixels) &&
             stbi_write_tga("rgb.tga",51,37,3,pixels) &&
             stbi_write_jpg("rgb.jpg",51,37,3,pixels,91) &&
             stbi_write_hdr("rgb.hdr",51,37,3,hdr));
}
