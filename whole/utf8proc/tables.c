/* Export only the immutable Unicode database using the pinned host ABI.
   The resulting Rust source contains constants, no upstream C functions. */
#include <utf8proc.h>
#include <stdio.h>
#include <utf8proc_data.c>
#define LEN(a) (sizeof(a)/sizeof((a)[0]))
#define TABLE(arr, ty) do { \
    printf("pub static %s:[%s;%zu]=[\n", #arr, ty, LEN(arr)); \
    for (size_t i=0;i<LEN(arr);i++) printf("%d,%s",(int)arr[i], i%20==19?"\n":""); \
    puts("];"); \
} while(0)
int main(void) {
    TABLE(utf8proc_sequences,"u16");
    TABLE(utf8proc_stage1table,"u16");
    TABLE(utf8proc_stage2table,"u16");
    TABLE(utf8proc_combinations_second,"i32");
    TABLE(utf8proc_combinations_combined,"i32");
    printf("#[repr(C,align(%zu))] pub struct RawProperty(pub [u8;%zu]);\n",
           _Alignof(utf8proc_property_t),sizeof(utf8proc_property_t));
    printf("pub static utf8proc_properties:[RawProperty;%zu]=[\n", LEN(utf8proc_properties));
    for(size_t i=0;i<LEN(utf8proc_properties);i++) {
        const unsigned char *p=(const unsigned char *)&utf8proc_properties[i];
        fputs("RawProperty([",stdout);
        for(size_t j=0;j<sizeof(utf8proc_property_t);j++) printf("%u,",p[j]);
        puts("]),");
    }
    puts("];");
    return ferror(stdout);
}
