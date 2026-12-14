#include <ft2build.h>
#include FT_FREETYPE_H
#include <stdint.h>
#include <stdio.h>

int main(int argc, char **argv) {
    FT_Library library;
    FT_Face face;
    if (argc != 2 || FT_Init_FreeType(&library) ||
        FT_New_Face(library, argv[1], 0, &face) || !FT_HAS_COLOR(face) ||
        FT_Select_Size(face, 0)) return 1;
    unsigned count = 0;
    FT_UInt glyph;
    for (FT_ULong ch = FT_Get_First_Char(face, &glyph); glyph;
         ch = FT_Get_Next_Char(face, ch, &glyph)) {
        if (FT_Load_Glyph(face, glyph, FT_LOAD_COLOR)) return 2;
        FT_Bitmap *bitmap = &face->glyph->bitmap;
        if (!bitmap->width || !bitmap->rows) continue;
        if (bitmap->pixel_mode != FT_PIXEL_MODE_BGRA ||
            bitmap->pitch < 0 || (unsigned)bitmap->pitch < bitmap->width * 4) return 3;
        uint32_t header[] = {(uint32_t)ch, glyph, bitmap->width, bitmap->rows,
                             (uint32_t)face->glyph->bitmap_left, (uint32_t)face->glyph->bitmap_top};
        if (fwrite(header, sizeof(header), 1, stdout) != 1) return 4;
        for (unsigned y = 0; y < bitmap->rows; ++y)
            if (fwrite(bitmap->buffer + y * bitmap->pitch, 4, bitmap->width, stdout) != bitmap->width)
                return 5;
        ++count;
    }
    fprintf(stderr, "%u\n", count);
    FT_Done_Face(face);
    FT_Done_FreeType(library);
    return count && !fflush(stdout) ? 0 : 6;
}
