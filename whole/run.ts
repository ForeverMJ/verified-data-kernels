import {initializeJob} from "./initialize_job"
import {stateInputContext} from "./xxhash/state_input_context"
import {permissionContext} from "./permission_context"
// Each library has an independent Boulder round journal and private product repository.
import * as fs from "node:fs"
import {join,resolve} from "node:path"
import {execFileSync,spawnSync} from "node:child_process"
import {createHash} from "node:crypto"

const [enginePath,baselinePath,outputPath,campaignName,...selected]=Bun.argv.slice(2)
if (!outputPath || !process.env.OPENCODE_BIN || !process.env.RUST_TOOLCHAIN) throw Error("expected BOULDER BASELINES NEW_OUTPUT and toolchain environment")
const engine=resolve(enginePath), baselines=resolve(baselinePath), output=resolve(outputPath)
const here=import.meta.dir
const {dispatch,loadTasks}=await import(join(engine,"src/orchestrator/scheduler.ts"))
const {runRounds}=await import(join(engine,"src/orchestrator/roundLoop.ts"))
const {mergeGate}=await import(join(engine,"src/orchestrator/git.ts"))
const unicode=campaignName==="utf8proc-full"
const xxhash=campaignName==="xxhash-full"
const legacy=campaignName==="xxhash-stream"
const drwav=campaignName==="drwav-full"
const block=campaignName==="lz4-block"
const hc=campaignName==="lz4-hc"
const stb=campaignName==="stb-full"
const full=unicode||xxhash||drwav||stb
const manifest=JSON.parse(fs.readFileSync(join(here,"wave.json"),"utf8"))
if(unicode){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/utf8proc.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.utf8proc={api:Object.keys(surface.declared_host_functions),source:[["utf8proc.h",1,814],["utf8proc.c",1,855]],
    note:"Implement every function and the exported utf8proc_utf8class byte array. Generated immutable tables available via include!(\"tables.rs\"); include it at crate root. The table file defines upstream-named arrays utf8proc_sequences, utf8proc_stage1table, utf8proc_stage2table (u16), utf8proc_combinations_second and utf8proc_combinations_combined (i32), and utf8proc_properties [RawProperty;8555]. RawProperty is repr(C,align(4)) tuple of [u8;24], identical in memory to the C property struct on Linux x86-64 little endian. Decode property fields directly from it (first 4 i16, next 5 u16, comb packed at byte 18, flags bytes 20/21). Use libc malloc/realloc/free for C caller ownership, callback function pointer ABI, nullable pointers, option enums and data object. No external crate, never embed or call C algorithms. Include all helpers and all code in one response. Use std (not no_std)."}
}
if(xxhash){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/xxhash.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.xxhash={api:[...Object.keys(surface.declared_host_functions),...surface.extra_exported_functions],source:[],
    note:"Implement the complete scalar xxHash library, including exact legacy and XXH3 state layouts, allocations, reset/update/copy/digest, canonical converters, seeded/secret/secret-and-seed modes and key generation. Handle stack allocated, zero initialized and copied states exactly as in upstream. Never buffer all input or embed C. Keep scalar hot loops, preserved ABI and return codes. Keep the submission concise enough to fit one answer. Export all 49 symbols. Use std; guarded unsafe for FFI is allowed."}
}
if(legacy){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/xxhash.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.xxhash={api:Object.keys(surface.declared_host_functions).filter(k=>!k.startsWith("XXH3_")),
    source:[["xxhash.h",1173,1219],["xxhash.h",1856,2550],["xxhash.h",4800,4843]],
    note:"Port all the listed classic streaming, canonical and 128-bit value APIs. Use exact repr(C) caller-owned state layouts from the pin, no buffering of all previous input. Version is 805. Seeded one-shot and streaming must agree for all chunking. Do not implement XXH3 hashing in this task. Preserve the sign and integer value of comparison results."}
}
if(drwav){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/alaw.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.alaw={api:Object.keys(surface.declared_host_functions),source:[],
    note:"Implement the complete Linux dr_wav C ABI in one Rust source, including its caller-owned repr(C) structures, memory/file/callback readers and writers, RIFF/RF64/Wave64/AIFF, decoded PCM and ADPCM, seek and metadata. Preserve callback layout and allocator ownership as in the pinned source. Use libc allocation and stdio FFI as needed, never use external audio libraries or the original C implementation. No stubs or silent unsupported implementations. Keep the answer concise enough to finish a complete candidate."}
}
if(block){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.lz4={api:fs.readFileSync(join(here,"lz4/block-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Implement every function in the pinned lib/lz4.c block codec. For valid inputs the compressed bytes must match upstream C exactly, including accelerations, table types, dictionary histories, destination sizes and streaming. Match every public and exposed internal ABI and caller-owned state layouts. No FFI to LZ4 or other codecs. The previous candidate passed the byte corpus but diverged from upstream incomplete decoding semantics. Audit the streaming and partial decoding states against the pinned source. Prioritize faithfully porting the original compressor's match search and sequence encoding and bounded reads/writes."}
}
if(hc){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.lz4={api:fs.readFileSync(join(here,"lz4/hc-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Port all of lz4hc.c to Rust, match compressed bytes at every compression level including optimal parser and hash-chain paths. Match ABI for caller-owned state, dictionary and streaming. As upstream does, you may import LZ4_compressBound from the separately built block codec. Do not import any other LZ4 symbol or link upstream HC code. Implement core internal helpers locally."}
}
if(campaignName==="lz4-frame"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.lz4={api:fs.readFileSync(join(here,"lz4/frame-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Port the complete lz4frame.c and lz4file.c modules including decompression state machine, dictionaries, custom allocation, checksums, block and frame options, resume and FILE seeking. Import the same LZ4_* block and HC and XXH32* symbols as the C modules from separately built components via extern C. No importing any LZ4F_* functions or using external frame codecs. All 46 functions are required in one lib.rs. Match upstream return and frame bytes."}
}
if(campaignName==="lz4-hash"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.lz4={api:fs.readFileSync(join(here,"lz4/hash-symbols.txt"),"utf8").trim().split("\n"),
    source:[["lib/xxhash.h",1,328],["lib/xxhash.c",1,1035]],
    note:"Port precisely the bundled xxhash version 0.6.5. Preserve caller-owned state layouts, streaming state copies, canonical encoding, allocation and the behavior of each function at this pin. Implement the algorithms entirely in Rust, no other hash provider."}
}
if(stb){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/stb.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.stb={api:Object.keys(surface.declared_host_functions),source:[],
    note:"Port the complete pinned stb_image.h ABI and supported decoding formats, including JPEG (progressive and baseline), PNG, BMP, TGA, GIF, PSD, HDR, PIC if enabled and PNM. Match the exact pinned info2 structure, decoding math, conversion to 8/16/float, color and option handling, file positions, callbacks, memory ownership and bundled inflate functions. Use Rust for all codecs, no bindings to other image libraries, no format placeholders. Complete standalone source."}
}
if(campaignName==="zlib-inflate" || campaignName==="zlib-inflate-link"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:fs.readFileSync(join(here,"zlib/inflate-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Port the full inflate.c, infback.c, inftrees.c and inffast.c algorithm and all public inflate* APIs to Rust. Match the pinned implementation's incremental consumption, totals, data_type, checksums, gzip headers, bit state, window/dictionaries, custom allocators and callback ABI. The separate checksum and allocation modules expose adler32, crc32, zcalloc, zcfree through C ABI. Do not call an external inflater or zlib. Provide the complete code as one lib.rs."}
}
if(campaignName==="zlib-crc" || campaignName==="zlib-crc-host"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:["crc32","crc32_z","get_crc_table","crc32_combine","crc32_combine64","crc32_combine_gen","crc32_combine_gen64","crc32_combine_op"],
    source:[["crc32.c",455,510],["crc32.c",550,600],["crc32.c",2470,2505],["crc32.c",2840,2930]],
    note:"Port the complete scalar CRC32 behavior, including constant table pointer, full unsigned long return bits and arbitrary combine operators in their documented domain. Dynamically selected CPU optimizations may use an equivalent Rust implementation. Do not use any external CRC implementation. Linux x86-64 unsigned long is 64 bits."}
}
if(campaignName==="zlib-encode"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:fs.readFileSync(join(here,"zlib/deflate-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Translate the entire deflate.c and trees.c encoder and its read-only deflate_copyright array. Match compression output, z_stream layout, every public state field, flush modes, compression strategies, dictionaries, custom allocators, caller ownership, return codes, and the pinned version 1.4.0.1-motley. Export all 17 functions and the data symbol. Rust must implement the encoder; only adler32/crc32/crc32_z, z_errmsg and zcalloc/zcfree may be supplied by companion zlib modules. Code may call libc."}
}
if(campaignName==="zlib-wrappers"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:fs.readFileSync(join(here,"zlib/wrapper-symbols.txt"),"utf8").trim().split("\n"),
    source:[["compress.c",1,160],["uncompr.c",1,150],["zutil.c",1,350],["zutil.h",1,270],["zlib.h",30,240]],
    note:"Implement pinned compress/uncompress and zutil modules completely. Export zcalloc/zcfree and the z_errmsg pointer array with their original ABI for the other independently ported modules. Use extern C imports for the raw deflate/inflate stream primitives from companion modules. Never import the public convenience APIs you are implementing. Correctly handle empty input, destination exhaustion, lengths, errors, version and Linux x86_64 compile flags for the pinned default shared build."}
}
if(campaignName==="zlib-gzip"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:fs.readFileSync(join(here,"zlib/gzip-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Port all four gzip file C modules with exact public gzFile prefix layout, streaming read/write and file seek semantics, transparent mode, buffering, formatting, error state and handle ownership. Use the separate public z_stream APIs via extern C and standard POSIX services. No external gzip library. Implement the x86-64 System V gzprintf variadic ABI and gzvprintf va_list accurately on stable Rust 1.90, including floating-point arguments; a naked function assembly ABI bridge to the Rust implementation is allowed. Export all 32 functions."}
}
if(campaignName==="zlib-crc-host"){
  manifest.deflate.source.push(["crc32.c",1629,1853],["crc32.c",1939,2006],["crc32.c",2932,2955])
  manifest.deflate.note+=" For this x86_64 profile implement real carry-less multiply folding via std::arch intrinsics on supported CPUs and the scalar fallback. Export the companion internal crc32_hw_built symbol consistent with the compiled accelerated path for zlibCompileFlags. Actually use the hardware path on eligible input. The pinned binary reports hardware support compiled."
}
if(campaignName==="zstd-ddict"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.zstd={api:["ZSTD_createDDict","ZSTD_createDDict_advanced","ZSTD_createDDict_byReference","ZSTD_estimateDDictSize","ZSTD_freeDDict","ZSTD_getDictID_fromDDict","ZSTD_initStaticDDict","ZSTD_sizeof_DDict"],
    source:[],note:"Port zstd_ddict.c completely including linked internal ZSTD_DDict_dictContent, ZSTD_DDict_dictSize, ZSTD_copyDDictParameters and ZSTD_createDDict_advanced_internal. The supplied field offsets and sizes describe this Linux x86-64 ABI. Import ZSTD_loadDEntropy from the separate decompression module, with signature size_t(entropy*,const void*,size_t). Preserve the pinned signed error encoding, custom allocator callbacks, by-reference and by-copy, trained dictionaries, static workspaces and overflow handling. ZSTD_dlm_byCopy=0, byRef=1; ZSTD_dct_auto=0, rawContent=1, fullDict=2. Dictionary magic 0xEC30A437."}
}
if(campaignName==="zstd-common"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.zstd={api:["ZSTD_versionNumber","ZSTD_versionString","ZSTD_isDeterministicBuild","ZSTD_isError","ZSTD_getErrorCode","ZSTD_getErrorName","ZSTD_getErrorString"],
    source:[["lib/common/zstd_common.c",1,90],["lib/common/error_private.c",1,130],["lib/common/error_private.h",42,94],["lib/zstd_errors.h",55,135],["lib/zstd.h",230,250],["lib/common/portability_macros.h",235,256]],
    note:"Port both common modules in full. Export ERR_getErrorString for linkage of companion modules. This Linux build keeps full error strings and enables no output-changing options. Return stable NUL-terminated strings and match all size_t and enum bit patterns."}
}
if(campaignName==="png-set"){
  const names=fs.readFileSync(join(here,"png/set-symbols.txt"),"utf8").trim().split("\n")
  const internal=["png_check_keyword","png_ensure_fcTL_is_valid","png_set_text_2"]
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.png={api:names.filter(n=>!internal.includes(n)),source:[],
    note:"Port all 49 linked functions in pngset.c including internal "+internal.join(", ")+". Match caller and library ownership, APNG metadata, palette/transparency, text and unknown chunks, chunk validity, allocator/error handling and setter side effects. Exact field offsets for this host are supplied. Import companion libpng functions via extern C, including png_get_valid from the Rust getter module, and standard C runtime as needed. Do not redefine the other modules."}
}
if(campaignName==="png-get"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.png={api:fs.readFileSync(join(here,"png/get-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Port every function in the configured pngget.c. The host offset/size table for private structures comes from the pinned C compiler. Use these byte offsets, correct signedness, null handling, ownership and out parameters. Only import the upstream companion helpers png_XYZ_from_xy, png_check_IHDR, png_fixed, png_muldiv, png_warning and libc as needed. Never delegate a getter to the C original. Linux x86-64."}
}
const groups:Record<string,{units:string[],symbols:Record<string,string>}>=JSON.parse(fs.readFileSync(join(here,"flac/remaining.json"),"utf8"))
const groupName=campaignName?.startsWith("flac-")?campaignName.slice(5):""
const flacGroup=Object.hasOwn(groups,groupName)?groups[groupName]:undefined
const pngGroups:typeof groups=JSON.parse(fs.readFileSync(join(here,"png/remaining.json"),"utf8"))
const pngGroupName=campaignName?.startsWith("png-")?campaignName.slice(4):""
const pngGroup=Object.hasOwn(pngGroups,pngGroupName)?pngGroups[pngGroupName]:undefined
const zstdGroups:typeof groups=JSON.parse(fs.readFileSync(join(here,"zstd/remaining.json"),"utf8"))
Object.assign(zstdGroups,JSON.parse(fs.readFileSync(join(here,"zstd/encoder-slices.json"),"utf8")))
const zstdGroupName=campaignName?.startsWith("zstd-")?campaignName.slice(5):""
const zstdGroup=Object.hasOwn(zstdGroups,zstdGroupName)?zstdGroups[zstdGroupName]:undefined
const groupArgs=flacGroup?[groupName]:pngGroup?[pngGroupName]:zstdGroup?[zstdGroupName]:[]
if(pngGroup || zstdGroup){
  const selectedGroup=(pngGroup || zstdGroup)!
  const key=pngGroup?"png":"zstd"
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory",key+".json"),"utf8"))
  const publicNames=new Set([...Object.keys(surface.declared_host_functions),...surface.extra_exported_functions])
  const api=Object.keys(selectedGroup.symbols).filter(n=>publicNames.has(n))
  const internal=Object.keys(selectedGroup.symbols).filter(n=>!publicNames.has(n))
  for(const name of Object.keys(manifest)) delete manifest[name]
  const requirements=pngGroup
    ? "Preserve the full pinned libpng behavior, including zlib, allocator callbacks, longjmp error paths, ownership, layout, transforms and APNG. Use supplied host offsets."
    : "Preserve the full pinned Zstandard algorithms, actual bitstream encodings, native CPU/assembly paths, state layouts, deterministic output, allocation and threading. Match the exact Linux x86-64 configuration. Use Rust intrinsics or global_asm for native routines as applicable."
  manifest[key]={api,internal,source:[],note:"Your lib.rs is a Rust static archive for ONE group. The verifier supplies and links every companion object automatically. Declare companion functions and data as extern C using their exact upstream names. All accepted Rust archives are combined at final link. Implement every symbol OWNED by this group, including internal symbols. The source can depend on the listed companion symbols. Port all configured compilation units "+selectedGroup.units.join(", ")+". "+requirements+" Only import symbols owned by companion units or normal operating system/runtime dependencies. Never call another PNG or Zstandard provider. Required symbols (nm kinds): "+JSON.stringify(selectedGroup.symbols)}
}
if(flacGroup){
  const internal=Object.keys(flacGroup.symbols)
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:[],internal,source:[],note:"Port the full pinned C units "+flacGroup.units.join(", ")+". Keep complete x86_64 native paths, CPU feature selection, and the actual ISA-specific intrinsics via std::arch where the original has SIMD. Match rounding, memory ownership, byte order, floating-point and integer overflow behavior and struct/data layout. Keep all entry points and data tables from the configured group. Use external C ABI calls only for companion modules and libc/libm. Export exactly the listed FLAC symbols. Keep any additional Rust helpers private without no_mangle. Required symbols (nm kinds): "+JSON.stringify(flacGroup.symbols)}
}
if(campaignName==="flac-encoder"){
  const symbols=fs.readFileSync(join(here,"flac/encoder-symbols.txt"),"utf8").trim().split("\n").map(s=>s.split(" "))
  const internal=["process_frame_thread_","process_frame_thread_inner_"]
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:symbols.filter(([n,k])=>k==="T" && !internal.includes(n)).map(([n])=>n),internal,source:[],
    note:"Port all configured stream_encoder.c including its frame and subframe selection, native multithreaded paths and callbacks, metadata handling, verification decoder, checked allocation, settings, file and stream initialization and finalization. Match the upstream compressed bytes across compression levels. Native FLAC Linux x86_64, no Ogg, 64 bit words. Link companion modules via extern C and libc/pthreads. Export all distinct symbols including arrays and the two thread routines: "+symbols.map(s=>s.join(" ")).join(", ")}
}
if(campaignName==="flac-decoder"){
  const symbols=fs.readFileSync(join(here,"flac/decoder-symbols.txt"),"utf8").trim().split("\n").map(s=>s.split(" "))
  const internal=["FLAC__stream_decoder_get_input_bytes_unconsumed"]
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:symbols.filter(([n,k])=>k==="T" && !internal.includes(n)).map(([n])=>n),internal,source:[],
    note:"Port the full configured stream_decoder.c state machine and its private structures. Native FLAC, no Ogg build; the Ogg APIs must preserve upstream status. Implement frame sync, all metadata and subframe paths, CRC, LPC and Rice residuals using companion functions, initialization, seek, flush/reset, finish and callback ownership across stream/FILE/filename use. Use external C symbols only for unchanged companion modules or libc. Preserve the loaded permissions of const decoder status pointer arrays, including after dynamic relocation. Define all these exact object symbols and types in the Rust static library: "+symbols.map(s=>s.join(" ")).join(", ")}
}
if(campaignName==="flac-bitio"){
  const internal=fs.readFileSync(join(here,"flac/bitio-symbols.txt"),"utf8").trim().split("\n")
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:[],internal,source:[],note:"Implement all 52 internal functions from the entire configured bitreader.c and bitwriter.c as exported C ABI symbols in one Rust module. Linux x86-64 64-bit word mode and little endian. Preserve the exact object layouts, CRC state, callback short reads, pointer lifetime, buffer capacity and growth, UTF-8 encoded integers, Rice coding, unary bits, read limits, seek/sync and bit packing. Use C allocation and only companion CRC functions/tables and FLAC__STREAM_METADATA_LENGTH_LEN from the rest of libFLAC. Required linked symbols: "+internal.join(", ")}
}
if(campaignName==="flac-iterators"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:fs.readFileSync(join(here,"flac/iterator-symbols.txt"),"utf8").trim().split("\n"),source:[],
    note:"Implement all of pinned metadata_iterators.c including 45 functions and 2 exported string pointer arrays FLAC__Metadata_ChainStatusString and FLAC__Metadata_SimpleIteratorStatusString. Match seek/write callbacks, file/stat, immutability, padding, chain and iterator ownership, replacement/transfers, allocator, and error states. Use libc and pinned companion FLAC modules via extern C. The host is x86_64 glibc, native FLAC only. Implement actual file editing. All C callers may use library or application-owned metadata objects."}
}
if(campaignName==="flac-metadata"){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/flac.json"),"utf8"))
  const names=fs.readFileSync(join(here,"flac/metadata-symbols.txt"),"utf8").trim().split("\n")
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:names.filter(n=>n in surface.declared_host_functions),source:[],
    note:"Port all 51 metadata_object.c functions including the internal FLAC__metadata_object_delete_data and FLAC__metadata_object_cuesheet_track_delete_data. Import other linked FLAC modules and exported data via extern C. Match the pinned host ABI and caller-visible allocation/ownership, copy/resize/clone/delete, seek table, picture, cuesheet, Vorbis comment and decoder callback behavior. Use C-compatible allocations. Output a single complete lib.rs."}
}
if(campaignName==="flac-format"){
  const surface=JSON.parse(fs.readFileSync(join(here,"inventory/flac.json"),"utf8"))
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.flac={api:Object.keys(surface.declared_host_functions).filter(n=>n.startsWith("FLAC__format_")),
    source:[],
    note:"Migrate this entire format.c including 80 exported format constants/string arrays, all 10 public functions, and linked internal Rice and allocation helpers. Preserve struct layout, stable storage, data export types and sizes including relocatable C string pointer arrays (mutable pointer data for version/vendor; Rust Sync wrapper allowed). All constants and diagnostics must match. PACKAGE_VERSION is 1.5.0, no GIT defines. Use C allocation when exposing C-owned buffers. Export five internal functions in the intermediate cdylib including Rice contents init/clear/ensure_size and partition order helpers. No C implementation linkage."}
}
if(campaignName==="zlib-adler-host"){
  for(const key of Object.keys(manifest)) delete manifest[key]
  manifest.deflate={api:["adler32_z","adler32","adler32_combine","adler32_combine64"],
    source:[["adler32.c",1,248],["adler32.c",637,950]],
    note:"Port pinned Adler including its real x86 SIMD checksum path and runtime CPU check, correct scalar fallback and all unsigned long ABI behavior for unusual states. Provide adler32_simd_built() for zlibCompileFlags, reporting the actual compiled capability. Use std::arch x86_64 intrinsics (SAD or pmaddubsw), no external checksum implementations. Match short inputs and null buffers."}
}
if(campaignName==="zlib-inflate-link"){
  manifest.deflate.note+=" This is the integrated module. Remove local allocator and checksum definitions and import adler32, crc32, zcalloc, zcfree from companion modules with the same ABI. Export the exact NUL-terminated 49-byte read-only inflate_copyright object from the supplied inftrees.c. Preserve the accepted stream implementation. For this seed the only required changes are companion linkage and the missing data export."
}
const profiles:Record<string,{gate:string,test:string,source?:string,accept:(v:Record<string,number>,api:string[])=>boolean}>={
  families:{gate:"check.sh",test:"compare.py",accept:(v,api)=>api.every(s=>v[s]>0)},
  "utf8proc-full":{gate:"utf8proc/check.sh",test:"utf8proc/gate.py",accept:(v,api)=>v.linkedFunctions===api.length && v.linkedData===1 && v.upstreamExecutables===7},
  "zlib-encode":{gate:"zlib/check_encode.sh",test:"zlib/encode.c",source:"zlib/source.py",accept:v=>v.deflateSymbols===17 && v.comparedBytes===6056283},
  "zlib-wrappers":{gate:"zlib/check_wrappers.sh",test:"zlib/wrappers.c",accept:v=>v.wrapperSymbols===13 && v.comparedBytes===31180},
  "zlib-gzip":{gate:"zlib/check_gzip.sh",test:"zlib/gzip.c",source:"zlib/source.py",accept:v=>v.gzipSymbols===32 && v.comparedBytes===26118},
  "zlib-crc-host":{gate:"zlib/check_crc_host.sh",test:"zlib/crc.py",accept:v=>v.crcFunctions===8 && v.tableEntries===256 && v.calls===1900},
  "zstd-ddict":{gate:"zstd/check_ddict.sh",test:"zstd/ddict.c",source:"zstd/ddict_source.py",accept:v=>v.moduleFunctions===12 && v.dictionaryRoundTrips===15},
  "zstd-common":{gate:"zstd/check_common.sh",test:"zstd/common.py",accept:v=>v.publicFunctions===7 && v.comparedReturns===1051},
  "png-set":{gate:"png/check_set.sh",test:"png/get.py",source:"png/source.py",accept:v=>v.setterSymbols===49 && v.getterSymbols===82 && v.upstreamImages===3 && v.versionedFunctions===271},
  "png-get":{gate:"png/check.sh",test:"png/get.py",source:"png/source.py",accept:v=>v.getterSymbols===82 && v.upstreamImages===3},
  "flac-encoder":{gate:"flac/check_encoder.sh",test:"flac/decoder.py",source:"flac/decoder_source.py",accept:v=>v.moduleSymbols===71 && v.upstreamChecks===187},
  "flac-decoder":{gate:"flac/check_decoder.sh",test:"flac/decoder.py",source:"flac/decoder_source.py",accept:v=>v.moduleSymbols===52 && v.upstreamChecks===403 && v.dataObjects===97},
  "flac-bitio":{gate:"flac/check_bitio.sh",test:"flac/bitio.py",source:"flac/bitio_source.py",accept:v=>v.linkedFunctions===52 && v.upstreamSuites===2 && v.upstreamChecks===61},
  "flac-iterators":{gate:"flac/check_iterators.sh",test:"flac/metadata.py",source:"flac/metadata_source.py",accept:v=>v.moduleFunctions===45 && v.upstreamChecks===206},
  "flac-metadata":{gate:"flac/check_metadata.sh",test:"flac/metadata.py",source:"flac/metadata_source.py",accept:v=>v.moduleFunctions===51 && v.upstreamChecks===177},
  "flac-format":{gate:"flac/check.sh",test:"flac/format.py",source:"flac/source.py",accept:v=>v.functions===15 && v.dataExports===80 && v.upstreamChecks===175},
  "zlib-adler-host":{gate:"zlib/check_adler.sh",test:"zlib/adler.py",accept:v=>v.adlerFunctions===4 && v.calls===5632},
  "zlib-crc":{gate:"zlib/check_crc.sh",test:"zlib/crc.py",accept:v=>v.crcFunctions===8 && v.tableEntries===256 && v.calls===1900},
  "zlib-inflate-link":{gate:"zlib/check_link_inflate.sh",test:"zlib/stream.c",source:"zlib/source.py",accept:v=>v.inflateSymbols===21 && v.comparedBytes===1912575},
  "zlib-inflate":{gate:"zlib/check.sh",test:"zlib/stream.c",source:"zlib/source.py",accept:v=>v.inflateSymbols===21 && v.comparedBytes===1912575},
  "stb-full":{gate:"stb/check.sh",test:"stb/decode.c",source:"stb/source.py",accept:v=>v.linkedFunctions===47 && v.decodedBytes===743596},
  "drwav-full":{gate:"drwav/check.sh",test:"drwav/wave_io.c",source:"drwav/source.py",accept:v=>v.linkedFunctions===94 && v.roundTripBytes===28582 && v.fourccBytePairs===262144},
  "xxhash-full":{gate:"xxhash/check.sh",test:"xxhash/check.py",source:"xxhash/source.py",accept:v=>v.linkedFunctions===49 && v.officialSanity===1 && v.cliComparisons===4},
  "xxhash-stream":{gate:"xxhash/check_legacy.sh",test:"xxhash/legacy.c",accept:v=>v.legacyOutputBytes===51748},
  "lz4-hash":{gate:"lz4/check_hash.sh",test:"lz4/hash.c",accept:v=>v.hashSymbols===19 && v.comparedBytes===459564},
  "lz4-frame":{gate:"lz4/check_frame.sh",test:"lz4/frames.c",source:"lz4/frame_source.py",accept:v=>v.frameSymbols===46 && v.comparedBytes===785994},
  "lz4-hc":{gate:"lz4/check_hc.sh",test:"lz4/hc.c",source:"lz4/hc_source.py",accept:v=>v.hcSymbols===34 && v.comparedBytes===91713},
  "lz4-block":{gate:"lz4/check.sh",test:"lz4/blocks.c",source:"lz4/source.py",accept:v=>v.blockSymbols===50 && v.upstreamBlockTests>0 && v.comparedBytes===15963340},
}
if(flacGroup) profiles[campaignName!]={gate:"flac/check_remaining.sh",test:"flac/roundtrip.c",source:"flac/remaining_source.py",accept:v=>v.moduleSymbols===Object.keys(flacGroup.symbols).length && v.comparedStreams===4 && v.comparedBytes===765929}
if(pngGroup) profiles[campaignName!]={gate:"png/check_remaining.sh",test:"png/remaining.py",source:"png/remaining_source.py",accept:v=>v.groupSymbols===Object.keys(pngGroup.symbols).length && v.publicFunctions===271 && v.upstreamCases===8}
if(zstdGroup) profiles[campaignName!]={gate:"zstd/check_remaining.sh",test:"zstd/stream.c",source:"zstd/remaining_source.py",accept:v=>v.groupSymbols===Object.keys(zstdGroup.symbols).length && v.encodedBytes===546231 && v.streams===6 && v.dictionaryRoundTrips===15}
const profile=profiles[campaignName ?? "families"]
if(!profile)throw Error("unknown campaign "+campaignName)
const checker=join(here,profile.gate)
function checkerFailure(run: {error?: Error, signal: string | null, status: number | null}) {
  if (run.error) return run.error.message
  if (run.signal) return "terminated by "+run.signal
  if (run.status===126 || run.status===127) return "checker command unavailable (exit "+run.status+")"
  return ""
}
const hash=(value:string|Buffer)=>createHash("sha256").update(value).digest("hex")
const record=(file:string,data:unknown)=>{fs.writeFileSync(file+".tmp",JSON.stringify(data,null,2)+"\n");fs.renameSync(file+".tmp",file)}
const git=(cwd:string,...args:string[])=>execFileSync("git",["-C",cwd,...args],{encoding:"utf8"}).trim()
for(const key of selected) if(!(key in manifest)) throw Error("Unknown target "+key)
const specs=(selected.length?selected:Object.keys(manifest)).map(key=>({id:key,problem:"lib.rs",tests:profile.test,milestone:full?"complete-abi-upstream-checkpoint":(campaignName??"first-api-family"),timeoutMs:(drwav||stb||campaignName==="zlib-inflate"||campaignName==="zlib-encode"||campaignName==="zstd-encode14")?900000:600000}))
initializeJob(output,{L2:specs})
const assignments=dispatch(await loadTasks(output),1)
async function migrate({task,workerId,branch}:any){
  const key=task.id, spec=manifest[key], base=join(baselines,key), dir=join(output,key), repo=join(dir,"product")
  fs.mkdirSync(repo,{recursive:true})
  const baseline=JSON.parse(fs.readFileSync(join(base,"baseline.json"),"utf8"))
  if (!spec.api.every((s:string)=>baseline.exported_functions.includes(s))) throw Error("API missing from baseline "+key)
  git(repo,"init","-q","-b","main");git(repo,"config","user.name","Boulder");git(repo,"config","user.email","boulder@localhost")
  record(join(repo,"contract.json"),{pin:baseline.pin,api:spec.api,internal:spec.internal,checker:hash(fs.readFileSync(join(here,profile.test))),oracle:baseline.sha256})
  git(repo,"add",".");git(repo,"commit","-qm","Freeze first API family and oracle before generation")
  let previous="",feedback="",editError="",accepted=false,providerUnavailable=false
  const excerpts=profile.source?execFileSync("python3",[join(here,profile.source),join(base,"original"),...(groupArgs.length?groupArgs:campaignName==="zlib-encode"?["deflate"]:campaignName==="zlib-gzip"?["gzip"]:campaignName==="png-set"?["set"]:campaignName==="flac-iterators"?["iterators"]:campaignName==="flac-encoder"?["encoder"]:[])],{encoding:"utf8"}):spec.source.map(([file,start,end]:[string,number,number])=>fs.readFileSync(join(base,"original",file),"utf8").split("\n").slice(start-1,end).join("\n")).join("\n")
  if(campaignName==="zlib-crc-host")previous=fs.readFileSync(join(here,"results/modules/zlib-crc/lib.rs"),"utf8")
  if(block)previous=fs.readFileSync(join(here,"results/modules/lz4-block/lib.rs"),"utf8")
  const repairDir=process.env.MIGRATION_REPAIR_ROUND
  if(repairDir){
    const old=JSON.parse(fs.readFileSync(join(repairDir,"receipt.json"),"utf8"))
    const oldRepo=join(repairDir,"../product")
    const oldContract=JSON.parse(fs.readFileSync(join(oldRepo,"contract.json"),"utf8"))
    if(oldContract.pin!==baseline.pin || JSON.stringify(oldContract.api)!==JSON.stringify(spec.api) || JSON.stringify(oldContract.internal)!==JSON.stringify(spec.internal))throw Error("repair contract mismatch")
    const seedBranch="agent/goal-w"+old.workerId+"-"+key+"-"+old.round
    previous=execFileSync("git",["-C",oldRepo,"show",seedBranch+":lib.rs"],{encoding:"utf8"})
    if(hash(previous)!==old.sourceSha256)throw Error("repair source digest mismatch")
    feedback=fs.readFileSync(join(repairDir,"gate.log"),"utf8").slice(-3500)
    if(process.env.MIGRATION_REPLAY_GATE==="1"){
      const seed=join(dir,"seed.rs")
      fs.writeFileSync(seed,previous)
      const replay=spawnSync("bash",[checker,key,seed,join(base,"original.so"),...groupArgs],{encoding:"utf8",timeout:120000})
      const log=[replay.stdout,replay.stderr,replay.error||replay.signal].filter(Boolean).join("\n")
      fs.writeFileSync(join(dir,"seed-gate.log"),log)
      const failure=checkerFailure(replay)
      if(failure)throw Error("seed checker failed: "+failure+"; see "+join(dir,"seed-gate.log"))
      if(replay.status===0)throw Error("seed already passes current module gate")
      feedback=log.slice(-3500)
    }
  }
  const report=await runRounds({
    loadState:async()=>({round:0,history:[]}),saveState:async(s:unknown)=>record(join(dir,"state.json"),s),
    markAbandoned:async()=>{},goalReached:async()=>accepted,budgetExhausted:async()=>false,
    runRound:async(n:number)=>{
      if(providerUnavailable)await Bun.sleep(Math.min(120000,30000*2**(n-2)))
      const attempt=join(dir,"round-"+n);fs.mkdirSync(attempt)
      const seedHash=previous?hash(previous):undefined
      const instructions=repairDir?'Return only JSON in the form {"edits":[{"old":"exact unique source fragment","new":"replacement"}]}. Edits apply sequentially and each old fragment must occur exactly once. For repeated identical text explicitly set "all":true. Preserve all existing functions. Supply the exact edits necessary to finish the migration.':'Return only completed source.'
      const lines=previous.split("\n")
      const diagnostics=repairDir && /^error(?:\[|:)/m.test(feedback) ? [...feedback.matchAll(/--> [^\n]+?\.rs:(\d+):\d+/g)] : []
      const locations=[...new Set(diagnostics.map(m=>Number(m[1])))].filter(line=>line>=1 && line<=lines.length)
      const focused=locations.length>0 && locations.length<=8 && !feedback.includes("error[E0080]")
      const permissionSource=repairDir && permissionContext(previous,feedback)
      const writeSizeMismatch=repairDir && drwav && feedback.includes("drwav_target_write_size_bytes mode=")
      const rustWriteSize=writeSizeMismatch && previous.match(/^export!\(drwav_target_write_size_bytes\([\s\S]*?^\}\);/m)?.[0]
      const cWriteSize=writeSizeMismatch && excerpts.match(/^extern drwav_uint64 drwav_target_write_size_bytes\([^;\n]*\)\n\{[\s\S]*?return fileSizeBytes;\n\}/m)?.[0]
      const stateInputSource=repairDir && xxhash && stateInputContext(previous,excerpts,feedback)
      const taskPrompt=stateInputSource
        ? stateInputSource+"\n"+instructions+"\nGate diagnostic:\n"+feedback
        : rustWriteSize && cWriteSize
        ? "Repair drwav_target_write_size_bytes for the pinned Linux x86-64 ABI. Preserve the C return value, caller rounding mode and floating-point exception flags for all defined inputs. No tools or third-party crates. "+instructions+"\nPinned C implementation:\n"+cWriteSize+"\nRust seed function:\n"+rustWriteSize+"\nNative gate diagnostic (reference first):\n"+feedback
        : permissionSource
        ? "Repair the loaded data permissions of the named exported objects in this Rust 2021 library. Preserve the upstream ABI, contents and sizes. "+instructions+"\nRelevant seed lines:\n"+permissionSource+"\nGate diagnostic:\n"+feedback
        : focused
        ? "Repair the compiler errors in this Rust 2021 candidate. "+instructions+" The complete seed is stored by Boulder. Only the exact surrounding lines are shown here. Do not change unrelated code.\n"+locations.map(line=>lines.slice(Math.max(0,line-30),line+22).join("\n")).join("\n…\n")+"\nCompiler diagnostics:\n"+feedback
        : "Migrate this public API family of "+baseline.repo+(groupArgs.length?" to one Rust 2021 staticlib module using stable Rust 1.90. ":" to a standalone Rust 2021 lib.rs using stable Rust 1.90. ")+instructions+" Export the exact upstream ABI with #[no_mangle] pub (unsafe where appropriate) extern \"C\" fn. Use std. No third-party crates or linking to an installed original library. No tools. Preserve buffer lengths, state and return values. Implement every listed function.\n"+spec.api.join(", ")+"\n"+spec.note+"\nPinned upstream excerpts:\n"+excerpts+(previous?"\nPrevious candidate:\n"+previous:"")+(feedback?"\nGate diagnostic:\n"+feedback:"")
      const prompt=editError ? taskPrompt+"\nPrevious edit response was rejected: "+editError : taskPrompt
      editError=""
      const promptFile=join(attempt,"prompt");fs.writeFileSync(promptFile,prompt)
      const child=Bun.spawn([process.execPath,join(here,"../tools/worker.ts"),engine,join(attempt,"empty"),promptFile,String(task.timeoutMs)],{env:{...process.env,MIGRATION_MODEL:"openai/gpt-6.2-sol"},stdout:"pipe",stderr:"pipe"})
      const [stdout,stderr,status]=await Promise.all([new Response(child.stdout).text(),new Response(child.stderr).text(),child.exited])
      const info=stdout.trim()?JSON.parse(stdout):{exit:status}
      const events=fs.existsSync(join(attempt,"empty/events.ndjson"))?fs.readFileSync(join(attempt,"empty/events.ndjson"),"utf8").trim().split("\n").filter(Boolean).map(l=>JSON.parse(l)):[]
      const body=events.filter(e=>e.type==="text").map(e=>e.part.text).join("\n").trim()
      const providerError=events.find(e=>e.type==="error")?.error
      providerUnavailable=Boolean(providerError && /server error|unavailable|rate limit|overloaded/i.test(providerError.data?.message??""))
      const launchFailed=events.length===0 && (info.exit===126 || info.exit===127)
      let gate=launchFailed?"worker-launch-failed":"no-candidate", counts={},sha=""
      let checkerError=""
      let candidate=body
      if(repairDir && body){
        try {
          const patch=JSON.parse(body.replace(/^```(?:json)?\s*|\s*```$/g,""))
          if(!Array.isArray(patch.edits)||!patch.edits.length)throw Error("expected a nonempty edits array")
          candidate=previous
          for(const edit of patch.edits){
            if(typeof edit.old!=="string"||!edit.old||typeof edit.new!=="string")throw Error("invalid replacement")
            const parts=candidate.split(edit.old)
            if(parts.length<2 || (parts.length!==2 && edit.all!==true))throw Error("edit must match the source uniquely unless all is true")
            candidate=parts.join(edit.new)
          }
          if(candidate===previous)throw Error("candidate did not change")
        } catch(err){candidate=""; editError=String(err)}
      }
      if (status===0 && !info.timeout && info.strays===0 && candidate && events.some(e=>e.type==="step_finish")){
        previous=repairDir?candidate:(body.match(/^```(?:rust|rs)?\s*\n([\s\S]*?)\n```$/)?.[1]??body)+"\n"
        sha=hash(previous)
        git(repo,"switch","-qc",branch+"-"+n);fs.writeFileSync(join(repo,"lib.rs"),previous);git(repo,"add","lib.rs");git(repo,"commit","-qm","OpenCode generated API family")
        gate=mergeGate(repo,branch+"-"+n,()=>{
          const run=spawnSync("bash",[checker,key,join(repo,"lib.rs"),join(base,"original.so"),...groupArgs],{encoding:"utf8",timeout:120000})
          checkerError=checkerFailure(run)
          fs.writeFileSync(join(attempt,"gate.log"),[run.stdout,run.stderr,checkerError].filter(Boolean).join("\n"))
          if(checkerError)return false
          if(run.status!==0){feedback=([run.stdout,run.stderr,run.error||run.signal].filter(Boolean).join("\n") || "gate exited "+run.status).slice(-3500);return false}
          counts=JSON.parse(run.stdout.trim())
          return profile.accept(counts,spec.api)
        })
        if(checkerError)gate="checker-failed"
        accepted=gate==="merged"
      }else if(!repairDir || !feedback)feedback=stderr.slice(-500)||"Worker did not return a completed text response."
      record(join(attempt,"receipt.json"),{workerId,engine:git(engine,"rev-parse","HEAD"),round:n,info,providerUnavailable,promptSha256:hash(prompt),responseSha256:hash(body),sourceSha256:sha,seedSha256:seedHash,responseFormat:repairDir?"edits":"source",gate,counts})
      if(checkerError)throw Error("candidate checker failed: "+checkerError+"; see "+join(attempt,"gate.log"))
      if(launchFailed)throw Error("OpenCode launcher exited "+info.exit+" before emitting any events; verify OPENCODE_BIN runs with an isolated HOME. See "+join(attempt,"empty/stderr.log"))
      console.log(key,n,gate,Math.round((info.durationMs||0)/1000)+"s",feedback.slice(-180))
      return [{taskId:key,passed:Number(accepted),total:1,passRate:Number(accepted),produced:accepted?["lib.rs"]:[],continuationAllowed:!accepted}]
    }
  },3)
  record(join(dir,"result.json"),{key,pin:baseline.pin,wholeLibraryAccepted:false,familyAccepted:accepted,api:spec.api,report})
  return accepted
}
for (const assignment of assignments) {
  try {
    if (!await migrate(assignment)) process.exitCode=1
  } catch (error) {
    console.error(assignment.task.id,String(error))
    process.exitCode=1
  }
}
