#include <climits>
#include <cstdarg>
#include "clip.cpp"
#include <iterator>

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    clip_image_u8 image;
    bool ok;
    if (std::string(argv[1]) == "bytes") {
        std::ifstream stream(argv[2], std::ios::binary);
        std::vector<unsigned char> bytes((std::istreambuf_iterator<char>(stream)), {});
        ok = clip_image_load_from_bytes(bytes.data(), bytes.size(), &image);
    } else {
        ok = clip_image_load_from_file(argv[2], &image);
    }
    if (!ok) return 3;
    fwrite(&image.nx, sizeof(image.nx), 1, stdout);
    fwrite(&image.ny, sizeof(image.ny), 1, stdout);
    return fwrite(image.buf.data(), 1, image.buf.size(), stdout) != image.buf.size();
}
