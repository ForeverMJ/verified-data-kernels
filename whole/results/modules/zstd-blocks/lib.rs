#![allow(non_snake_case)]

use std::arch::x86_64::_bzhi_u64;
use std::ffi::{c_int, c_uint, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr;

const BASIC: c_uint = 0;
const RLE: c_uint = 1;
const COMPRESSED: c_uint = 2;
const REPEAT: c_uint = 3;

const REPEAT_NONE: c_uint = 0;
const REPEAT_CHECK: c_uint = 1;
const REPEAT_VALID: c_uint = 2;

const LAZY: c_uint = 4;
const BTULTRA: c_uint = 8;

const GENERIC: usize = 0usize.wrapping_sub(1);
const DST_TOO_SMALL: usize = 0usize.wrapping_sub(70);

#[inline]
fn is_error(code: usize) -> bool {
    code > 0usize.wrapping_sub(120)
}

#[repr(C)]
pub struct HufTables {
    table: [usize; 257],
    repeat_mode: c_uint,
}

#[repr(C)]
struct FseTables {
    of: [u32; 193],
    ml: [u32; 363],
    ll: [u32; 329],
    of_repeat: c_uint,
    ml_repeat: c_uint,
    ll_repeat: c_uint,
}

#[repr(C)]
struct EntropyTables {
    huf: HufTables,
    fse: FseTables,
}

#[repr(C)]
struct CompressedBlockState {
    entropy: EntropyTables,
    rep: [u32; 3],
}

#[repr(C)]
pub struct SeqDef {
    off_base: u32,
    lit_length: u16,
    ml_base: u16,
}

#[repr(C)]
struct SeqStore {
    sequences_start: *mut SeqDef,
    sequences: *mut SeqDef,
    lit_start: *mut u8,
    lit: *mut u8,
    ll_code: *mut u8,
    ml_code: *mut u8,
    of_code: *mut u8,
    max_nb_seq: usize,
    max_nb_lit: usize,
    long_length_type: c_uint,
    long_length_pos: u32,
}

#[repr(C)]
struct HufMetadata {
    h_type: c_uint,
    description: [u8; 128],
    description_size: usize,
}

#[repr(C)]
struct FseMetadata {
    ll_type: c_uint,
    of_type: c_uint,
    ml_type: c_uint,
    tables: [u8; ((53 * 9 + 36 * 9 + 32 * 8 + 7) / 8)],
    tables_size: usize,
    last_count_size: usize,
}

#[repr(C)]
struct EntropyMetadata {
    huf: HufMetadata,
    fse: FseMetadata,
}

#[repr(C)]
struct CompressionParameters {
    window_log: u32,
    chain_log: u32,
    hash_log: u32,
    search_log: u32,
    min_match: u32,
    target_length: u32,
    strategy: c_uint,
}

#[repr(C)]
struct CustomMem {
    alloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    free: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    opaque: *mut c_void,
}

#[repr(C)]
struct ExternalSequence {
    offset: c_uint,
    lit_length: c_uint,
    match_length: c_uint,
    rep: c_uint,
}

type SequenceProducer = unsafe extern "C" fn(
    *mut c_void,
    *mut ExternalSequence,
    usize,
    *const c_void,
    usize,
    *const c_void,
    usize,
    c_int,
    usize,
) -> usize;

#[repr(C)]
struct CctxParams {
    format: c_uint,
    c_params: CompressionParameters,
    frame_params: [c_int; 3],
    compression_level: c_int,
    force_window: c_int,
    target_c_block_size: usize,
    src_size_hint: c_int,
    attach_dict_pref: c_uint,
    literal_compression_mode: c_uint,
    nb_workers: c_int,
    job_size: usize,
    overlap_log: c_int,
    rsyncable: c_int,
    ldm_params: [u32; 6],
    enable_dedicated_dict_search: c_int,
    in_buffer_mode: c_uint,
    out_buffer_mode: c_uint,
    block_delimiters: c_uint,
    validate_sequences: c_int,
    post_block_splitter: c_uint,
    pre_block_splitter_level: c_int,
    max_block_size: usize,
    use_row_match_finder: c_uint,
    deterministic_ref_prefix: c_int,
    custom_mem: CustomMem,
    prefetch_cdict_tables: c_uint,
    enable_match_finder_fallback: c_int,
    ext_seq_prod_state: *mut c_void,
    ext_seq_prod_func: Option<SequenceProducer>,
    search_for_external_repcodes: c_uint,
}

#[repr(C)]
struct Workspace {
    pointers: [*mut c_void; 7],
    alloc_failed: u8,
    oversized_duration: c_int,
    phase: c_uint,
    is_static: c_uint,
}

#[repr(C)]
struct Xxh64State {
    total_len: u64,
    v: [u64; 4],
    mem: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
struct SeqCollector {
    collect_sequences: c_int,
    start: *mut ExternalSequence,
    index: usize,
    max_sequences: usize,
}

#[repr(C)]
struct Window {
    next_src: *const u8,
    base: *const u8,
    dict_base: *const u8,
    dict_limit: u32,
    low_limit: u32,
    nb_overflow_corrections: u32,
}

#[repr(C)]
struct LdmCandidate {
    split: *const u8,
    hash: u32,
    checksum: u32,
    bucket: *mut c_void,
}

#[repr(C)]
struct LdmState {
    window: Window,
    hash_table: *mut c_void,
    loaded_dict_end: u32,
    bucket_offsets: *mut u8,
    split_indices: [usize; 64],
    candidates: [LdmCandidate; 64],
}

#[repr(C)]
struct RawSeq {
    offset: u32,
    lit_length: u32,
    match_length: u32,
}

#[repr(C)]
struct RawSeqStore {
    seq: *mut RawSeq,
    pos: usize,
    pos_in_sequence: usize,
    size: usize,
    capacity: usize,
}

#[repr(C)]
struct OptState {
    lit_freq: *mut c_uint,
    lit_length_freq: *mut c_uint,
    match_length_freq: *mut c_uint,
    off_code_freq: *mut c_uint,
    match_table: *mut c_void,
    price_table: *mut c_void,
    sums_and_prices: [u32; 8],
    price_type: c_uint,
    symbol_costs: *const EntropyTables,
    literal_compression_mode: c_uint,
}

#[repr(C)]
struct MatchState {
    window: Window,
    loaded_dict_end: u32,
    next_to_update: u32,
    hash_log3: u32,
    row_hash_log: u32,
    tag_table: *mut u8,
    hash_cache: [u32; 8],
    hash_salt: u64,
    hash_salt_entropy: u32,
    hash_table: *mut u32,
    hash_table3: *mut u32,
    chain_table: *mut u32,
    force_non_contiguous: c_int,
    dedicated_dict_search: c_int,
    opt: OptState,
    dict_match_state: *const MatchState,
    c_params: CompressionParameters,
    ldm_seq_store: *const RawSeqStore,
    prefetch_cdict_tables: c_int,
    lazy_skipping: c_int,
}

#[repr(C)]
struct BlockState {
    prev: *mut CompressedBlockState,
    next: *mut CompressedBlockState,
    match_state: MatchState,
}

#[repr(C)]
struct InBuffer {
    src: *const c_void,
    size: usize,
    pos: usize,
}

#[repr(C)]
struct LocalDict {
    dict_buffer: *mut c_void,
    dict: *const c_void,
    dict_size: usize,
    content_type: c_uint,
    cdict: *mut c_void,
}

#[repr(C)]
struct PrefixDict {
    dict: *const c_void,
    dict_size: usize,
    content_type: c_uint,
}

#[repr(C)]
struct BlockSplitCtx {
    full: SeqStore,
    first_half: SeqStore,
    second_half: SeqStore,
    current: SeqStore,
    next: SeqStore,
    partitions: [u32; 197],
    entropy_metadata: EntropyMetadata,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: c_uint,
    c_params_changed: c_int,
    bmi2: c_int,
    requested_params: CctxParams,
    applied_params: CctxParams,
    simple_api_params: CctxParams,
    dict_id: u32,
    dict_content_size: usize,
    workspace: Workspace,
    block_size_max: usize,
    pledged_src_size_plus_one: u64,
    consumed_src_size: u64,
    produced_c_size: u64,
    xxh_state: Xxh64State,
    custom_mem: CustomMem,
    pool: *mut c_void,
    static_size: usize,
    seq_collector: SeqCollector,
    is_first_block: c_int,
    initialized: c_int,
    seq_store: SeqStore,
    ldm_state: LdmState,
    ldm_sequences: *mut RawSeq,
    max_nb_ldm_sequences: usize,
    extern_seq_store: RawSeqStore,
    block_state: BlockState,
    tmp_workspace: *mut c_void,
    tmp_wksp_size: usize,
    buffered_policy: c_uint,
    in_buff: *mut u8,
    in_buff_size: usize,
    in_to_compress: usize,
    in_buff_pos: usize,
    in_buff_target: usize,
    out_buff: *mut u8,
    out_buff_size: usize,
    out_buff_content_size: usize,
    out_buff_flushed_size: usize,
    stream_stage: c_uint,
    frame_ended: u32,
    expected_in_buffer: InBuffer,
    stable_in_not_consumed: usize,
    expected_out_buffer_size: usize,
    local_dict: LocalDict,
    cdict: *const c_void,
    prefix_dict: PrefixDict,
    mtctx: *mut c_void,
    trace_ctx: u64,
    ext_block_split_ctx: BlockSplitCtx,
    ext_seq_buf: *mut ExternalSequence,
    ext_seq_buf_capacity: usize,
}

const _: () = {
    assert!(size_of::<CctxParams>() == 224);
    assert!(size_of::<HufTables>() == 2064);
    assert!(size_of::<SeqStore>() == 80);
    assert!(size_of::<MatchState>() == 304);
    assert!(offset_of!(ZSTD_CCtx, applied_params) == 240);
    assert!(offset_of!(ZSTD_CCtx, seq_store) == 976);
    assert!(offset_of!(ZSTD_CCtx, block_state) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmp_workspace) == 3544);
};

type HufRepeatFn = unsafe extern "C" fn(
    *mut c_void, usize, *const c_void, usize, c_uint, c_uint,
    *mut c_void, usize, *mut usize, *mut c_uint, c_int,
) -> usize;

type HufUsingTableFn = unsafe extern "C" fn(
    *mut c_void, usize, *const c_void, usize, *const usize, c_int,
) -> usize;

// Entropy primitives and block-statistics builder supplied by companion units.
extern "C" {
    fn HUF_compress1X_repeat(
        dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
        max_symbol: c_uint, table_log: c_uint, wksp: *mut c_void, wksp_size: usize,
        table: *mut usize, repeat: *mut c_uint, flags: c_int,
    ) -> usize;
    fn HUF_compress4X_repeat(
        dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
        max_symbol: c_uint, table_log: c_uint, wksp: *mut c_void, wksp_size: usize,
        table: *mut usize, repeat: *mut c_uint, flags: c_int,
    ) -> usize;
    fn HUF_compress1X_usingCTable(
        dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
        table: *const usize, flags: c_int,
    ) -> usize;
    fn HUF_compress4X_usingCTable(
        dst: *mut c_void, cap: usize, src: *const c_void, size: usize,
        table: *const usize, flags: c_int,
    ) -> usize;
    fn HUF_estimateCompressedSize(table: *const usize, count: *const c_uint, max: c_uint)
        -> usize;
    fn FSE_optimalTableLog(max_log: c_uint, size: usize, max: c_uint) -> c_uint;
    fn FSE_normalizeCount(
        norm: *mut i16, log: c_uint, count: *const c_uint, size: usize,
        max: c_uint, low_prob: c_uint,
    ) -> usize;
    fn FSE_writeNCount(
        dst: *mut c_void, cap: usize, norm: *const i16, max: c_uint, log: c_uint,
    ) -> usize;
    fn FSE_buildCTable_rle(table: *mut u32, symbol: u8) -> usize;
    fn FSE_buildCTable_wksp(
        table: *mut u32, norm: *const i16, max: c_uint, log: c_uint,
        wksp: *mut c_void, wksp_size: usize,
    ) -> usize;
    fn HIST_count_wksp(
        count: *mut c_uint, max: *mut c_uint, src: *const c_void, size: usize,
        wksp: *mut c_void, wksp_size: usize,
    ) -> usize;
    fn HIST_countFast_wksp(
        count: *mut c_uint, max: *mut c_uint, src: *const c_void, size: usize,
        wksp: *mut c_void, wksp_size: usize,
    ) -> usize;
    fn ZSTD_buildBlockEntropyStats(
        store: *const SeqStore, prev: *const EntropyTables, next: *mut EntropyTables,
        params: *const CctxParams, metadata: *mut EntropyMetadata,
        wksp: *mut c_void, wksp_size: usize,
    ) -> usize;
}

#[inline]
unsafe fn copy_bytes(dst: *mut u8, src: *const u8, length: usize) {
    if length != 0 {
        ptr::copy_nonoverlapping(src, dst, length);
    }
}

#[inline]
unsafe fn write24(dst: *mut u8, val: u32) {
    dst.cast::<u16>().write_unaligned(val as u16);
    dst.add(2).write((val >> 16) as u8);
}

#[inline]
fn raw_literal_header_size(size: usize) -> usize {
    1 + (size > 31) as usize + (size > 4095) as usize
}

#[inline]
unsafe fn write_raw_literal_header(dst: *mut u8, size: usize, header: usize, kind: u32) {
    let size = size as u32;
    match header {
        1 => dst.write((kind + (size << 3)) as u8),
        2 => dst.cast::<u16>().write_unaligned((kind + 4 + (size << 4)) as u16),
        _ => dst.cast::<u32>().write_unaligned(kind + 12 + (size << 4)),
    }
}

#[inline]
fn compressed_literal_header_size(size: usize, allowance: usize) -> usize {
    3 + (size >= 1024 - allowance) as usize + (size >= 16384 - allowance) as usize
}

#[inline]
unsafe fn write_compressed_literal_header(
    dst: *mut u8, header: usize, kind: u32, single: bool, size: usize, compressed: usize,
) {
    let base = kind + ((size as u32) << 4);
    let compressed = compressed as u32;
    match header {
        3 => write24(dst, base + ((!single as u32) << 2) + (compressed << 14)),
        4 => dst.cast::<u32>().write_unaligned(base + 8 + (compressed << 18)),
        _ => {
            dst.cast::<u32>().write_unaligned(base + 12 + (compressed << 22));
            dst.add(4).write((compressed >> 10) as u8);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_noCompressLiterals(
    dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize,
) -> usize {
    let header = raw_literal_header_size(src_size);
    let total = src_size.wrapping_add(header);
    if total > dst_capacity {
        return DST_TOO_SMALL;
    }
    let dst = dst.cast::<u8>();
    write_raw_literal_header(dst, src_size, header, BASIC);
    copy_bytes(dst.add(header), src.cast(), src_size);
    total
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressRleLiteralsBlock(
    dst: *mut c_void, _dst_capacity: usize, src: *const c_void, src_size: usize,
) -> usize {
    let header = raw_literal_header_size(src_size);
    let dst = dst.cast::<u8>();
    write_raw_literal_header(dst, src_size, header, RLE);
    dst.add(header).write(src.cast::<u8>().read());
    header + 1
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressLiterals(
    dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize,
    entropy_workspace: *mut c_void, entropy_workspace_size: usize,
    prev_huf: *const HufTables, next_huf: *mut HufTables,
    strategy: c_uint, disable_literal_compression: c_int, suspect_uncompressible: c_int,
    bmi2: c_int,
) -> usize {
    copy_bytes(next_huf.cast(), prev_huf.cast(), size_of::<HufTables>());
    if disable_literal_compression != 0 {
        return ZSTD_noCompressLiterals(dst, dst_capacity, src, src_size);
    }
    let mut repeat = (*prev_huf).repeat_mode;
    let min_literals = if repeat == REPEAT_VALID {
        6
    } else {
        8usize.wrapping_shl(9u32.wrapping_sub(strategy).min(3))
    };
    if src_size < min_literals {
        return ZSTD_noCompressLiterals(dst, dst_capacity, src, src_size);
    }
    let header = compressed_literal_header_size(src_size, 0);
    if dst_capacity < header + 1 {
        return DST_TOO_SMALL;
    }
    let single = src_size < 256 || (repeat == REPEAT_VALID && header == 3);
    let compress: HufRepeatFn = if single { HUF_compress1X_repeat } else { HUF_compress4X_repeat };
    let flags = (bmi2 != 0) as c_int
        | (((strategy >= BTULTRA) as c_int) << 1)
        | (((strategy < LAZY && src_size <= 1024) as c_int) << 2)
        | (((suspect_uncompressible != 0) as c_int) << 3);
    let compressed = compress(
        dst.cast::<u8>().add(header).cast(), dst_capacity - header, src, src_size,
        255, 11, entropy_workspace, entropy_workspace_size,
        ptr::addr_of_mut!((*next_huf).table).cast(), &mut repeat, flags,
    );
    let min_log = if strategy >= BTULTRA { strategy - 1 } else { 6 };
    let min_gain = src_size.wrapping_shr(min_log) + 2;
    if compressed == 0 || compressed >= src_size - min_gain || is_error(compressed) {
        copy_bytes(next_huf.cast(), prev_huf.cast(), size_of::<HufTables>());
        return ZSTD_noCompressLiterals(dst, dst_capacity, src, src_size);
    }
    if compressed == 1 && (src_size >= 8 || {
        let bytes = src.cast::<u8>();
        let first = bytes.read();
        (1..src_size).all(|i| bytes.add(i).read() == first)
    }) {
        copy_bytes(next_huf.cast(), prev_huf.cast(), size_of::<HufTables>());
        return ZSTD_compressRleLiteralsBlock(dst, dst_capacity, src, src_size);
    }
    let kind = if repeat == REPEAT_NONE {
        ptr::addr_of_mut!((*next_huf).repeat_mode).write(REPEAT_CHECK);
        COMPRESSED
    } else {
        REPEAT
    };
    write_compressed_literal_header(dst.cast(), header, kind, single, src_size, compressed);
    header + compressed
}

static INVERSE_LOG_256: [u32; 256] = [
    0, 2048, 1792, 1642, 1536, 1453, 1386, 1329, 1280, 1236, 1197, 1162,
    1130, 1100, 1073, 1047, 1024, 1001, 980, 960, 941, 923, 906, 889,
    874, 859, 844, 830, 817, 804, 791, 779, 768, 756, 745, 734,
    724, 714, 704, 694, 685, 676, 667, 658, 650, 642, 633, 626,
    618, 610, 603, 595, 588, 581, 574, 567, 561, 554, 548, 542,
    535, 529, 523, 517, 512, 506, 500, 495, 489, 484, 478, 473,
    468, 463, 458, 453, 448, 443, 438, 434, 429, 424, 420, 415,
    411, 407, 402, 398, 394, 390, 386, 382, 377, 373, 370, 366,
    362, 358, 354, 350, 347, 343, 339, 336, 332, 329, 325, 322,
    318, 315, 311, 308, 305, 302, 298, 295, 292, 289, 286, 282,
    279, 276, 273, 270, 267, 264, 261, 258, 256, 253, 250, 247,
    244, 241, 239, 236, 233, 230, 228, 225, 222, 220, 217, 215,
    212, 209, 207, 204, 202, 199, 197, 194, 192, 190, 187, 185,
    182, 180, 178, 175, 173, 171, 168, 166, 164, 162, 159, 157,
    155, 153, 151, 149, 146, 144, 142, 140, 138, 136, 134, 132,
    130, 128, 126, 123, 121, 119, 117, 115, 114, 112, 110, 108,
    106, 104, 102, 100, 98, 96, 94, 93, 91, 89, 87, 85,
    83, 82, 80, 78, 76, 74, 73, 71, 69, 67, 66, 64,
    62, 61, 59, 57, 55, 54, 52, 50, 49, 47, 46, 44,
    42, 41, 39, 37, 36, 34, 33, 31, 30, 28, 26, 25,
    23, 22, 20, 19, 17, 16, 14, 13, 11, 10, 8, 7,
    5, 4, 2, 1,
];

#[repr(C)]
#[derive(Clone, Copy)]
struct SymbolTransform {
    delta_find_state: i32,
    delta_nb_bits: u32,
}

#[inline]
unsafe fn fse_transforms(table: *const u32, log: u32) -> *const SymbolTransform {
    table.add(1 + if log == 0 { 1 } else { 1usize << (log - 1) }).cast()
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_fseBitCost(
    ctable: *const u32, count: *const c_uint, max: c_uint,
) -> usize {
    let header = ctable.cast::<u16>();
    let log = header.read_unaligned() as u32;
    if (header.add(1).read_unaligned() as u32) < max {
        return GENERIC;
    }
    let transforms = fse_transforms(ctable, log);
    let bad_cost = (log + 1) << 8;
    let mut cost = 0usize;
    for s in 0..=max as usize {
        let frequency = count.add(s).read();
        if frequency == 0 {
            continue;
        }
        let delta = (*transforms.add(s)).delta_nb_bits;
        let nb = (delta >> 16) + 1;
        let from_threshold = (nb << 16).wrapping_sub(delta.wrapping_add(1u32 << log));
        let bits = (nb << 8).wrapping_sub((from_threshold << 8) >> log);
        if bits >= bad_cost {
            return GENERIC;
        }
        cost = cost.wrapping_add(frequency as usize * bits as usize);
    }
    cost >> 8
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_crossEntropyCost(
    norm: *const i16, accuracy_log: c_uint, count: *const c_uint, max: c_uint,
) -> usize {
    let shift = 8 - accuracy_log;
    let mut cost = 0usize;
    for s in 0..=max as usize {
        let norm = norm.add(s).read();
        let scaled = (if norm == -1 { 1 } else { norm as u32 }) << shift;
        cost = cost.wrapping_add(
            count.add(s).read().wrapping_mul(INVERSE_LOG_256[scaled as usize]) as usize,
        );
    }
    cost >> 8
}

unsafe fn entropy_cost(count: *const c_uint, max: c_uint, total: usize) -> usize {
    let mut cost = 0u32;
    for s in 0..=max as usize {
        let frequency = count.add(s).read();
        let scaled = (frequency.wrapping_mul(256) as usize / total)
            .max((frequency != 0) as usize);
        cost = cost.wrapping_add(frequency.wrapping_mul(INVERSE_LOG_256[scaled]));
    }
    (cost >> 8) as usize
}

unsafe fn ncount_cost(count: *const c_uint, max: c_uint, size: usize, fse_log: c_uint) -> usize {
    let mut scratch = MaybeUninit::<[u8; 512]>::uninit();
    let mut norm = MaybeUninit::<[i16; 53]>::uninit();
    let norm = norm.as_mut_ptr().cast::<i16>();
    let log = FSE_optimalTableLog(fse_log, size, max);
    let result = FSE_normalizeCount(norm, log, count, size, max, (size >= 2048) as c_uint);
    if is_error(result) {
        return result;
    }
    FSE_writeNCount(scratch.as_mut_ptr().cast(), 512, norm, max, log)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_selectEncodingType(
    repeat_mode: *mut c_uint, count: *const c_uint, max: c_uint,
    most_frequent: usize, nb_seq: usize, fse_log: c_uint, prev_ctable: *const u32,
    default_norm: *const i16, default_norm_log: u32, is_default_allowed: c_uint,
    strategy: c_uint,
) -> c_uint {
    let default_allowed = is_default_allowed != 0;
    if most_frequent == nb_seq {
        repeat_mode.write(REPEAT_NONE);
        return if default_allowed && nb_seq <= 2 { BASIC } else { RLE };
    }
    if strategy < LAZY {
        if default_allowed {
            let dynamic_min = ((1usize << default_norm_log) * (10 - strategy) as usize) >> 3;
            if repeat_mode.read() == REPEAT_VALID && nb_seq < 1000 {
                return REPEAT;
            }
            if nb_seq < dynamic_min || most_frequent < (nb_seq >> (default_norm_log - 1)) {
                repeat_mode.write(REPEAT_NONE);
                return BASIC;
            }
        }
    } else {
        let basic = if default_allowed {
            ZSTD_crossEntropyCost(default_norm, default_norm_log, count, max)
        } else {
            GENERIC
        };
        let repeat = if repeat_mode.read() != REPEAT_NONE {
            ZSTD_fseBitCost(prev_ctable, count, max)
        } else {
            GENERIC
        };
        let compressed = (ncount_cost(count, max, nb_seq, fse_log) << 3)
            .wrapping_add(entropy_cost(count, max, nb_seq));
        if basic <= repeat && basic <= compressed {
            repeat_mode.write(REPEAT_NONE);
            return BASIC;
        }
        if repeat <= compressed {
            return REPEAT;
        }
    }
    repeat_mode.write(REPEAT_CHECK);
    COMPRESSED
}

#[repr(C)]
struct BuildCTableWorkspace {
    norm: [i16; 53],
    scratch: [u32; 285],
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildCTable(
    dst: *mut c_void, dst_capacity: usize, next_ctable: *mut u32, fse_log: u32,
    kind: c_uint, count: *mut c_uint, max: u32, code_table: *const u8, nb_seq: usize,
    default_norm: *const i16, default_norm_log: u32, default_max: u32,
    prev_ctable: *const u32, prev_ctable_size: usize,
    entropy_workspace: *mut c_void, entropy_workspace_size: usize,
) -> usize {
    match kind {
        RLE => {
            let result = FSE_buildCTable_rle(next_ctable, max as u8);
            if is_error(result) {
                return result;
            }
            if dst_capacity == 0 {
                return DST_TOO_SMALL;
            }
            dst.cast::<u8>().write(code_table.read());
            1
        }
        REPEAT => {
            copy_bytes(next_ctable.cast(), prev_ctable.cast(), prev_ctable_size);
            0
        }
        BASIC => {
            let result = FSE_buildCTable_wksp(
                next_ctable, default_norm, default_max, default_norm_log,
                entropy_workspace, entropy_workspace_size,
            );
            if is_error(result) { result } else { 0 }
        }
        COMPRESSED => {
            let wksp = entropy_workspace.cast::<BuildCTableWorkspace>();
            let log = FSE_optimalTableLog(fse_log, nb_seq, max);
            let last_count = count.add(code_table.add(nb_seq - 1).read() as usize);
            let mut total = nb_seq;
            if last_count.read() > 1 {
                last_count.write(last_count.read() - 1);
                total -= 1;
            }
            let norm = ptr::addr_of_mut!((*wksp).norm).cast::<i16>();
            let result = FSE_normalizeCount(norm, log, count, total, max, (total >= 2048) as u32);
            if is_error(result) {
                return result;
            }
            let size = FSE_writeNCount(dst, dst_capacity, norm, max, log);
            if is_error(size) {
                return size;
            }
            let result = FSE_buildCTable_wksp(
                next_ctable, norm, max, log,
                ptr::addr_of_mut!((*wksp).scratch).cast(), size_of::<[u32; 285]>(),
            );
            if is_error(result) { result } else { size }
        }
        _ => GENERIC,
    }
}

static LL_BITS: [u8; 36] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

static ML_BITS: [u8; 53] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    1, 1, 1, 1, 2, 2, 3, 3, 4, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
];

static LL_DEFAULT_NORM: [i16; 36] = [
    4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1,
    2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1, -1, -1, -1, -1,
];

static ML_DEFAULT_NORM: [i16; 53] = [
    1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1,
    -1, -1, -1, -1, -1,
];

static OF_DEFAULT_NORM: [i16; 29] = [
    1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1,
    1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1,
];

struct BitStream {
    bits: u64,
    bit_pos: u32,
    dst: *mut u8,
    pos: usize,
    end: usize,
}

impl BitStream {
    #[inline(always)]
    unsafe fn add<const BMI2: bool>(&mut self, val: u64, n: u32) {
        let low = if BMI2 { _bzhi_u64(val, n) } else { val & ((1u64 << n) - 1) };
        self.bits |= low << self.bit_pos;
        self.bit_pos += n;
    }

    #[inline(always)]
    unsafe fn flush(&mut self) {
        let bytes = self.bit_pos >> 3;
        self.dst.add(self.pos).cast::<u64>().write_unaligned(self.bits);
        self.pos = (self.pos + bytes as usize).min(self.end);
        self.bit_pos &= 7;
        self.bits >>= bytes * 8;
    }
}

struct FseState {
    value: u32,
    states: *const u16,
    transforms: *const SymbolTransform,
    log: u32,
}

impl FseState {
    #[inline(always)]
    unsafe fn new(table: *const u32, symbol: u8) -> Self {
        let log = table.cast::<u16>().read_unaligned() as u32;
        let states = table.add(1).cast::<u16>();
        let transforms = fse_transforms(table, log);
        let transform = transforms.add(symbol as usize).read();
        let n = transform.delta_nb_bits.wrapping_add(1 << 15) >> 16;
        let initial = (n << 16).wrapping_sub(transform.delta_nb_bits);
        let index = ((initial >> n) as isize) + transform.delta_find_state as isize;
        Self { value: states.offset(index).read() as u32, states, transforms, log }
    }

    #[inline(always)]
    unsafe fn encode<const BMI2: bool>(&mut self, stream: &mut BitStream, symbol: u8) {
        let transform = self.transforms.add(symbol as usize).read();
        let n = self.value.wrapping_add(transform.delta_nb_bits) >> 16;
        stream.add::<BMI2>(self.value as u64, n);
        let index = ((self.value >> n) as isize) + transform.delta_find_state as isize;
        self.value = self.states.offset(index).read() as u32;
    }

    #[inline(always)]
    unsafe fn flush<const BMI2: bool>(&self, stream: &mut BitStream) {
        stream.add::<BMI2>(self.value as u64, self.log);
        stream.flush();
    }
}

#[derive(Clone, Copy)]
struct SequenceCodes {
    ml: *const u8,
    of: *const u8,
    ll: *const u8,
}

impl SequenceCodes {
    #[inline]
    fn at(self, n: usize) -> Self {
        Self {
            ml: self.ml.wrapping_add(n),
            of: self.of.wrapping_add(n),
            ll: self.ll.wrapping_add(n),
        }
    }
}

#[derive(Clone, Copy)]
struct SequenceTables {
    ml: *const u32,
    of: *const u32,
    ll: *const u32,
}

#[inline(always)]
unsafe fn encode_sequences_body<const BMI2: bool>(
    dst: *mut c_void, dst_capacity: usize, tables: SequenceTables, codes: SequenceCodes,
    sequences: *const SeqDef, nb_seq: usize,
) -> usize {
    if dst_capacity <= 8 {
        return DST_TOO_SMALL;
    }
    let mut stream = BitStream { bits: 0, bit_pos: 0, dst: dst.cast(), pos: 0, end: dst_capacity - 8 };
    let last = nb_seq - 1;
    let last_codes = codes.at(last);
    let ml = last_codes.ml.read();
    let of = last_codes.of.read();
    let ll = last_codes.ll.read();
    let mut ml_state = FseState::new(tables.ml, ml);
    let mut of_state = FseState::new(tables.of, of);
    let mut ll_state = FseState::new(tables.ll, ll);
    let seq = &*sequences.add(last);
    stream.add::<BMI2>(seq.lit_length as u64, LL_BITS[ll as usize] as u32);
    stream.add::<BMI2>(seq.ml_base as u64, ML_BITS[ml as usize] as u32);
    stream.add::<BMI2>(seq.off_base as u64, of as u32);
    stream.flush();

    for n in (0..last).rev() {
        let codes = codes.at(n);
        let ll = codes.ll.read();
        let of = codes.of.read();
        let ml = codes.ml.read();
        let ll_bits = LL_BITS[ll as usize] as u32;
        let of_bits = of as u32;
        let ml_bits = ML_BITS[ml as usize] as u32;
        of_state.encode::<BMI2>(&mut stream, of);
        ml_state.encode::<BMI2>(&mut stream, ml);
        ll_state.encode::<BMI2>(&mut stream, ll);
        let extra_bits = ll_bits + of_bits + ml_bits;
        if extra_bits >= 64 - 7 - (9 + 9 + 8) {
            stream.flush();
        }
        let seq = &*sequences.add(n);
        stream.add::<BMI2>(seq.lit_length as u64, ll_bits);
        stream.add::<BMI2>(seq.ml_base as u64, ml_bits);
        if extra_bits > 56 {
            stream.flush();
        }
        stream.add::<BMI2>(seq.off_base as u64, of_bits);
        stream.flush();
    }

    ml_state.flush::<BMI2>(&mut stream);
    of_state.flush::<BMI2>(&mut stream);
    ll_state.flush::<BMI2>(&mut stream);
    stream.bits |= 1u64 << stream.bit_pos;
    stream.bit_pos += 1;
    stream.flush();
    if stream.pos >= stream.end {
        return DST_TOO_SMALL;
    }
    stream.pos + (stream.bit_pos != 0) as usize
}

#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn encode_sequences_bmi2(
    dst: *mut c_void, dst_capacity: usize, tables: SequenceTables, codes: SequenceCodes,
    sequences: *const SeqDef, nb_seq: usize,
) -> usize {
    encode_sequences_body::<true>(dst, dst_capacity, tables, codes, sequences, nb_seq)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_encodeSequences(
    dst: *mut c_void, dst_capacity: usize,
    ml_table: *const u32, ml_code: *const u8, of_table: *const u32, of_code: *const u8,
    ll_table: *const u32, ll_code: *const u8,
    sequences: *const SeqDef, nb_seq: usize, _long_offsets: c_int, bmi2: c_int,
) -> usize {
    let tables = SequenceTables { ml: ml_table, of: of_table, ll: ll_table };
    let codes = SequenceCodes { ml: ml_code, of: of_code, ll: ll_code };
    if bmi2 != 0 {
        encode_sequences_bmi2(dst, dst_capacity, tables, codes, sequences, nb_seq)
    } else {
        encode_sequences_body::<false>(dst, dst_capacity, tables, codes, sequences, nb_seq)
    }
}

unsafe fn compress_subblock_literals(
    table: *const usize, meta: &HufMetadata, literals: *const u8, lit_size: usize,
    dst: *mut u8, cap: usize, bmi2: c_int, write_entropy: bool, entropy_written: &mut bool,
) -> usize {
    *entropy_written = false;
    if lit_size == 0 || meta.h_type == BASIC {
        return ZSTD_noCompressLiterals(dst.cast(), cap, literals.cast(), lit_size);
    }
    if meta.h_type == RLE {
        if cap < 4 {
            return DST_TOO_SMALL;
        }
        return ZSTD_compressRleLiteralsBlock(dst.cast(), cap, literals.cast(), lit_size);
    }
    let header = compressed_literal_header_size(lit_size, if write_entropy { 200 } else { 0 });
    if cap < header {
        return DST_TOO_SMALL;
    }

    let mut pos = header;
    let kind = if write_entropy { meta.h_type } else { REPEAT };
    if write_entropy && meta.h_type == COMPRESSED {
        if meta.description_size > cap - pos {
            return DST_TOO_SMALL;
        }
        copy_bytes(dst.add(pos), meta.description.as_ptr(), meta.description_size);
        pos += meta.description_size;
    }

    let single = header == 3;
    let compress: HufUsingTableFn = if single { HUF_compress1X_usingCTable } else { HUF_compress4X_usingCTable };
    let size = compress(
        dst.add(pos).cast(), cap - pos, literals.cast(), lit_size, table, (bmi2 != 0) as c_int,
    );
    if size == 0 || is_error(size) {
        return 0;
    }
    pos += size;
    let compressed = pos - header;
    if (!write_entropy && compressed >= lit_size)
        || header < compressed_literal_header_size(compressed, 0)
    {
        return ZSTD_noCompressLiterals(dst.cast(), cap, literals.cast(), lit_size);
    }

    write_compressed_literal_header(dst, header, kind, single, lit_size, compressed);
    *entropy_written = true;
    pos
}

unsafe fn sequence_tables(fse: *const FseTables) -> SequenceTables {
    SequenceTables {
        ml: ptr::addr_of!((*fse).ml).cast(),
        of: ptr::addr_of!((*fse).of).cast(),
        ll: ptr::addr_of!((*fse).ll).cast(),
    }
}

unsafe fn compress_subblock_sequences(
    fse: *const FseTables, meta: &FseMetadata,
    sequences: *const SeqDef, nb_seq: usize, codes: SequenceCodes,
    params: *const CctxParams, dst: *mut u8, cap: usize, bmi2: c_int,
    write_entropy: bool, entropy_written: &mut bool,
) -> usize {
    *entropy_written = false;
    if cap < 4 {
        return DST_TOO_SMALL;
    }
    let seq_head = if nb_seq < 128 {
        dst.write(nb_seq as u8);
        1
    } else if nb_seq < 0x7f00 {
        dst.write(((nb_seq >> 8) + 0x80) as u8);
        dst.add(1).write(nb_seq as u8);
        2
    } else {
        dst.write(0xff);
        dst.add(1).cast::<u16>().write_unaligned((nb_seq - 0x7f00) as u16);
        3
    };
    if nb_seq == 0 {
        return seq_head;
    }
    let mut pos = seq_head + 1;
    if write_entropy {
        if meta.tables_size > cap - pos {
            return DST_TOO_SMALL;
        }
        dst.add(seq_head).write(((meta.ll_type << 6) + (meta.of_type << 4) + (meta.ml_type << 2)) as u8);
        copy_bytes(dst.add(pos), meta.tables.as_ptr(), meta.tables_size);
        pos += meta.tables_size;
    } else {
        dst.add(seq_head).write(0xfc);
    }
    let tables = sequence_tables(fse);
    let bitstream_size = ZSTD_encodeSequences(
        dst.add(pos).cast(), cap - pos, tables.ml, codes.ml, tables.of, codes.of,
        tables.ll, codes.ll, sequences, nb_seq,
        ((*params).c_params.window_log > 57) as c_int, bmi2,
    );
    if is_error(bitstream_size) {
        return bitstream_size;
    }
    pos += bitstream_size;
    if write_entropy && meta.last_count_size != 0 && meta.last_count_size + bitstream_size < 4 {
        return 0;
    }
    if pos - seq_head < 4 {
        return 0;
    }
    *entropy_written = true;
    pos
}

unsafe fn compress_subblock(
    entropy: *const EntropyTables, meta: &EntropyMetadata,
    sequences: *const SeqDef, nb_seq: usize, literals: *const u8, lit_size: usize,
    codes: SequenceCodes, params: *const CctxParams, dst: *mut u8, cap: usize, bmi2: c_int,
    write_lit_entropy: bool, write_seq_entropy: bool,
    lit_entropy_written: &mut bool, seq_entropy_written: &mut bool, last_block: u32,
) -> usize {
    if cap < 3 {
        return DST_TOO_SMALL;
    }
    let lit_compressed = compress_subblock_literals(
        ptr::addr_of!((*entropy).huf.table).cast(), &meta.huf, literals, lit_size,
        dst.add(3), cap - 3, bmi2, write_lit_entropy, lit_entropy_written,
    );
    if lit_compressed == 0 || is_error(lit_compressed) {
        return lit_compressed;
    }
    let pos = 3 + lit_compressed;
    let seq_compressed = compress_subblock_sequences(
        ptr::addr_of!((*entropy).fse), &meta.fse, sequences, nb_seq, codes, params,
        dst.add(pos), cap - pos, bmi2, write_seq_entropy, seq_entropy_written,
    );
    if seq_compressed == 0 || is_error(seq_compressed) {
        return seq_compressed;
    }
    let total = pos + seq_compressed;
    write24(dst, last_block + 4 + (((total - 3) as u32) << 3));
    total
}

unsafe fn estimate_literals(
    literals: *const u8, size: usize, huf: *const HufTables, meta: &HufMetadata,
    workspace: *mut c_void, wksp_size: usize, write_entropy: bool,
) -> usize {
    match meta.h_type {
        BASIC => size,
        RLE => 1,
        COMPRESSED | REPEAT => {
            let count = workspace.cast::<c_uint>();
            let mut max = 255;
            let largest = HIST_count_wksp(count, &mut max, literals.cast(), size, workspace, wksp_size);
            if is_error(largest) {
                return size;
            }
            let mut estimate = HUF_estimateCompressedSize(ptr::addr_of!((*huf).table).cast(), count, max);
            if write_entropy {
                estimate += meta.description_size;
            }
            estimate + 3
        }
        _ => 0,
    }
}

unsafe fn estimate_symbol_type(
    kind: c_uint, codes: *const u8, max_code: c_uint, nb_seq: usize, fse: *const u32,
    extra_bits: Option<&[u8]>, norm: &[i16], norm_log: u32,
    workspace: *mut c_void, wksp_size: usize,
) -> usize {
    let count = workspace.cast::<c_uint>();
    let mut max = max_code;
    HIST_countFast_wksp(count, &mut max, codes.cast(), nb_seq, workspace, wksp_size);
    let mut bits = match kind {
        BASIC if (max as usize) < norm.len() => ZSTD_crossEntropyCost(norm.as_ptr(), norm_log, count, max),
        BASIC => GENERIC,
        COMPRESSED | REPEAT => ZSTD_fseBitCost(fse, count, max),
        _ => 0,
    };
    if is_error(bits) {
        return nb_seq * 10;
    }
    for i in 0..nb_seq {
        let code = codes.add(i).read();
        bits += extra_bits.map_or(code, |extra| extra[code as usize]) as usize;
    }
    bits / 8
}

unsafe fn estimate_sequences(
    codes: SequenceCodes, nb_seq: usize, fse: *const FseTables, meta: &FseMetadata,
    workspace: *mut c_void, wksp_size: usize, write_entropy: bool,
) -> usize {
    if nb_seq == 0 {
        return 3;
    }
    let tables = sequence_tables(fse);
    let of = estimate_symbol_type(
        meta.of_type, codes.of, 31, nb_seq, tables.of, None,
        &OF_DEFAULT_NORM, 5, workspace, wksp_size,
    );
    let ll = estimate_symbol_type(
        meta.ll_type, codes.ll, 35, nb_seq, tables.ll, Some(&LL_BITS),
        &LL_DEFAULT_NORM, 6, workspace, wksp_size,
    );
    let ml = estimate_symbol_type(
        meta.ml_type, codes.ml, 52, nb_seq, tables.ml, Some(&ML_BITS),
        &ML_DEFAULT_NORM, 6, workspace, wksp_size,
    );
    of + ll + ml + 3 + if write_entropy { meta.tables_size } else { 0 }
}

#[inline]
unsafe fn sequence_lengths(store: *const SeqStore, index: usize) -> (usize, usize) {
    let seq = &*(*store).sequences_start.add(index);
    let mut literals = seq.lit_length as usize;
    let mut matches = seq.ml_base as usize + 3;
    if (*store).long_length_pos == index as u32 {
        match (*store).long_length_type {
            1 => literals += 0x10000,
            2 => matches += 0x10000,
            _ => {}
        }
    }
    (literals, matches)
}

unsafe fn size_block_sequences(
    seq: *const SeqDef, nb_seq: usize, target: usize,
    avg_lit: usize, avg_seq: usize, first: bool,
) -> usize {
    let first_seq = &*seq;
    let mut budget = (first as usize) * 120 * 256 + first_seq.lit_length as usize * avg_lit + avg_seq;
    if budget > target {
        return 1;
    }
    let mut input = first_seq.lit_length as usize + first_seq.ml_base as usize + 3;
    for n in 1..nb_seq {
        let seq = &*seq.add(n);
        budget += seq.lit_length as usize * avg_lit + avg_seq;
        input += seq.lit_length as usize + seq.ml_base as usize + 3;
        if budget > target && budget < input * 256 {
            return n;
        }
    }
    nb_seq
}

#[inline]
fn update_rep(rep: &mut [u32; 3], off_base: u32, ll0: bool) {
    if off_base > 3 {
        *rep = [off_base - 3, rep[0], rep[1]];
    } else {
        let code = off_base.wrapping_sub(1).wrapping_add(ll0 as u32);
        if code > 0 {
            let offset = if code == 3 { rep[0].wrapping_sub(1) } else { rep[code as usize] };
            if code >= 2 {
                rep[2] = rep[1];
            }
            rep[1] = rep[0];
            rep[0] = offset;
        }
    }
}

unsafe fn compress_subblocks(
    store: *const SeqStore, prev: *const CompressedBlockState, next: *mut CompressedBlockState,
    meta: &EntropyMetadata, params: *const CctxParams,
    dst: *mut u8, dst_capacity: usize, src: *const u8, src_size: usize,
    bmi2: c_int, last_block: u32, workspace: *mut c_void, wksp_size: usize,
) -> usize {
    let sequences = (*store).sequences_start;
    let literals = (*store).lit_start;
    let nb_seq = ((*store).sequences as usize).wrapping_sub(sequences as usize) / size_of::<SeqDef>();
    let nb_lit = ((*store).lit as usize).wrapping_sub(literals as usize);
    let codes = SequenceCodes { ll: (*store).ll_code, ml: (*store).ml_code, of: (*store).of_code };
    let entropy = ptr::addr_of!((*next).entropy);
    let mut write_lit_entropy = meta.huf.h_type == COMPRESSED;
    let mut write_seq_entropy = true;
    let mut input_pos = 0;
    let mut output_pos = 0;
    let mut lit_pos = 0;
    let mut seq_pos = 0;

    if nb_seq > 0 {
        let target = (*params).target_c_block_size.max(1340);
        let est_lit = estimate_literals(
            literals, nb_lit, ptr::addr_of!((*entropy).huf), &meta.huf,
            workspace, wksp_size, write_lit_entropy,
        );
        let est_seq = estimate_sequences(
            codes, nb_seq, ptr::addr_of!((*entropy).fse), &meta.fse,
            workspace, wksp_size, write_seq_entropy,
        );
        let est_block = est_seq + est_lit + 3;
        let avg_lit = if nb_lit != 0 { est_lit * 256 / nb_lit } else { 256 };
        let avg_seq = (est_block - est_lit) * 256 / nb_seq;
        let nb_blocks = ((est_block + target / 2) / target).max(1);
        let budget = est_block * 256 / nb_blocks;
        if est_block > src_size {
            return 0;
        }

        for n in 0..nb_blocks - 1 {
            let seq_count = size_block_sequences(
                sequences.add(seq_pos), nb_seq - seq_pos, budget, avg_lit, avg_seq, n == 0,
            );
            if seq_pos + seq_count == nb_seq {
                break;
            }
            let mut lit_size = 0;
            let mut match_size = 0;
            for i in seq_pos..seq_pos + seq_count {
                let (ll, ml) = sequence_lengths(store, i);
                lit_size += ll;
                match_size += ml;
            }
            let decompressed = lit_size + match_size;
            let mut lit_written = false;
            let mut seq_written = false;
            let compressed = compress_subblock(
                entropy, meta, sequences.add(seq_pos), seq_count, literals.wrapping_add(lit_pos),
                lit_size, codes.at(seq_pos), params, dst.wrapping_add(output_pos),
                dst_capacity - output_pos, bmi2, write_lit_entropy, write_seq_entropy,
                &mut lit_written, &mut seq_written, 0,
            );
            if is_error(compressed) {
                return compressed;
            }
            if compressed > 0 && compressed < decompressed {
                input_pos += decompressed;
                lit_pos += lit_size;
                output_pos += compressed;
                seq_pos += seq_count;
                write_lit_entropy &= !lit_written;
                write_seq_entropy &= !seq_written;
            }
        }
    }

    let lit_size = nb_lit - lit_pos;
    let mut decompressed = lit_size;
    for i in seq_pos..nb_seq {
        decompressed += sequence_lengths(store, i).1;
    }
    let mut lit_written = false;
    let mut seq_written = false;
    let compressed = compress_subblock(
        entropy, meta, sequences.wrapping_add(seq_pos), nb_seq - seq_pos,
        literals.wrapping_add(lit_pos), lit_size, codes.at(seq_pos), params,
        dst.wrapping_add(output_pos), dst_capacity - output_pos, bmi2,
        write_lit_entropy, write_seq_entropy, &mut lit_written, &mut seq_written, last_block,
    );
    if is_error(compressed) {
        return compressed;
    }
    if compressed > 0 && compressed < decompressed {
        input_pos += decompressed;
        output_pos += compressed;
        seq_pos = nb_seq;
        write_lit_entropy &= !lit_written;
        write_seq_entropy &= !seq_written;
    }

    if write_lit_entropy {
        copy_bytes(
            ptr::addr_of_mut!((*next).entropy.huf).cast(),
            ptr::addr_of!((*prev).entropy.huf).cast(), size_of::<HufTables>(),
        );
    }
    if write_seq_entropy && [meta.fse.ll_type, meta.fse.ml_type, meta.fse.of_type]
        .iter().any(|&kind| kind == COMPRESSED || kind == RLE)
    {
        return 0;
    }
    if input_pos < src_size {
        let rest = src_size - input_pos;
        let block_size = rest + 3;
        if block_size > dst_capacity - output_pos {
            return DST_TOO_SMALL;
        }
        let out = dst.add(output_pos);
        write24(out, last_block + ((rest as u32) << 3));
        copy_bytes(out.add(3), src.add(input_pos), rest);
        output_pos += block_size;
        if seq_pos < nb_seq {
            let mut rep = ptr::addr_of!((*prev).rep).read();
            for i in 0..seq_pos {
                update_rep(
                    &mut rep, (*sequences.add(i)).off_base, sequence_lengths(store, i).0 == 0,
                );
            }
            ptr::addr_of_mut!((*next).rep).write(rep);
        }
    }
    output_pos
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSuperBlock(
    zc: *mut ZSTD_CCtx, dst: *mut c_void, dst_capacity: usize,
    src: *const c_void, src_size: usize, last_block: c_uint,
) -> usize {
    let mut metadata = MaybeUninit::<EntropyMetadata>::zeroed();
    let store = ptr::addr_of!((*zc).seq_store);
    let params = ptr::addr_of!((*zc).applied_params);
    let prev = (*zc).block_state.prev;
    let next = (*zc).block_state.next;
    let workspace = (*zc).tmp_workspace;
    let wksp_size = (*zc).tmp_wksp_size;

    let result = ZSTD_buildBlockEntropyStats(
        store, ptr::addr_of!((*prev).entropy), ptr::addr_of_mut!((*next).entropy),
        params, metadata.as_mut_ptr(), workspace, wksp_size,
    );
    if is_error(result) {
        return result;
    }

    compress_subblocks(
        store, prev, next, metadata.assume_init_ref(), params, dst.cast(), dst_capacity,
        src.cast(), src_size, (*zc).bmi2, last_block, workspace, wksp_size,
    )
}
