#include <archive.h>
#include <archive_entry.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

static const size_t sizes[] = {0, 17, 16384, 262147};
static const char *names[] = {"empty", "model/meta.txt", "model/tokens.dat", "model/weights.bin"};

static void check(struct archive *a, int status) {
    if (status != ARCHIVE_OK) {
        fprintf(stderr, "libarchive: %d %s\n", status, archive_error_string(a));
        exit(2);
    }
}

int main(int argc, char **argv) {
    if (argc != 3) return 1;
    unsigned char data[262147], restored[sizeof(data)];
    for (size_t i=0; i<sizeof(data); ++i)
        data[i]=(unsigned char)((i%11933u)*(i%251u)+(i/4096u));
    struct archive *a=archive_write_new();
    if (!a) return 2;
    check(a,archive_write_set_format_pax_restricted(a));
    check(a,archive_write_add_filter_zstd(a));
    check(a,archive_write_set_filter_option(a,"zstd","compression-level",argv[2]));
    check(a,archive_write_open_filename(a,argv[1]));
    for (size_t i=0; i<4; ++i) {
        struct archive_entry *e=archive_entry_new();
        if (!e) return 3;
        archive_entry_set_pathname(e,names[i]);
        archive_entry_set_filetype(e,AE_IFREG);
        archive_entry_set_perm(e,0644);
        archive_entry_set_size(e,(la_int64_t)sizes[i]);
        archive_entry_set_mtime(e,0,0);
        check(a,archive_write_header(a,e));
        if (archive_write_data(a,data,sizes[i])!=(la_ssize_t)sizes[i]) return 3;
        check(a,archive_write_finish_entry(a));
        archive_entry_free(e);
    }
    check(a,archive_write_close(a));
    if (archive_write_free(a)!=ARCHIVE_OK) return 3;
    a=archive_read_new();
    check(a,archive_read_support_format_tar(a));
    check(a,archive_read_support_filter_zstd(a));
    check(a,archive_read_open_filename(a,argv[1],4096));
    struct archive_entry *e;
    for (size_t i=0; i<4; ++i) {
        check(a,archive_read_next_header(a,&e));
        if (archive_filter_code(a,0)!=ARCHIVE_FILTER_ZSTD || strcmp(archive_entry_pathname(e),names[i])
            || archive_entry_size(e)!=(la_int64_t)sizes[i] || archive_entry_perm(e)!=0644) return 4;
        if (archive_read_data(a,restored,sizeof(restored))!=(la_ssize_t)sizes[i]
            || memcmp(data,restored,sizes[i])!=0) return 4;
    }
    if (archive_read_next_header(a,&e)!=ARCHIVE_EOF) return 4;
    check(a,archive_read_close(a));
    return archive_read_free(a)!=ARCHIVE_OK;
}
