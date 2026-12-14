#![crate_type = "staticlib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of, MaybeUninit};
use std::ptr::{self, addr_of, addr_of_mut};

const SET_BASIC: u32 = 0;
const SET_RLE: u32 = 1;
const SET_COMPRESSED: u32 = 2;
const SET_REPEAT: u32 = 3;

const REPEAT_NONE: u32 = 0;
const REPEAT_CHECK: u32 = 1;
const REPEAT_VALID: u32 = 2;

const ERROR_PARAMETER_UNSUPPORTED: usize = error(40);
const ERROR_MEMORY_ALLOCATION: usize = error(64);
const ERROR_DST_SIZE_TOO_SMALL: usize = error(70);

const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline]
fn is_error(result: usize) -> bool {
    result > error(120)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
}

#[repr(C)]
pub struct SeqCollector {
    pub collectSequences: c_int,
    pub seqStart: *mut ZSTD_Sequence,
    pub seqIndex: usize,
    pub maxSequences: usize,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    before_collector: [MaybeUninit<u8>; 936],
    seqCollector: SeqCollector,
    after_collector: [MaybeUninit<u8>; 4328],
}

#[repr(C)]
pub struct ZSTD_compressionParameters {
    pub windowLog: u32,
    pub chainLog: u32,
    pub hashLog: u32,
    pub searchLog: u32,
    pub minMatch: u32,
    pub targetLength: u32,
    pub strategy: u32,
}

#[repr(C, align(8))]
pub struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    before_literal_mode: [MaybeUninit<u8>; 40],
    literalCompressionMode: u32,
    after_literal_mode: [MaybeUninit<u8>; 148],
}

#[repr(C)]
pub struct SeqDef {
    pub offBase: u32,
    pub litLength: u16,
    pub mlBase: u16,
}

#[repr(C)]
pub struct SeqStore_t {
    pub sequencesStart: *mut SeqDef,
    pub sequences: *mut SeqDef,
    pub litStart: *mut u8,
    pub lit: *mut u8,
    pub llCode: *mut u8,
    pub mlCode: *mut u8,
    pub ofCode: *mut u8,
    pub maxNbSeq: usize,
    pub maxNbLit: usize,
    pub longLengthType: u32,
    pub longLengthPos: u32,
}

#[repr(C)]
pub struct ZSTD_hufCTables_t {
    pub CTable: [usize; 257],
    pub repeatMode: u32,
}

#[repr(C)]
pub struct ZSTD_fseCTables_t {
    pub offcodeCTable: [u32; 193],
    pub matchlengthCTable: [u32; 363],
    pub litlengthCTable: [u32; 329],
    pub offcode_repeatMode: u32,
    pub matchlength_repeatMode: u32,
    pub litlength_repeatMode: u32,
}

#[repr(C)]
pub struct ZSTD_entropyCTables_t {
    pub huf: ZSTD_hufCTables_t,
    pub fse: ZSTD_fseCTables_t,
}

#[repr(C)]
pub struct ZSTD_compressedBlockState_t {
    pub entropy: ZSTD_entropyCTables_t,
    pub rep: [u32; 3],
}

#[repr(C)]
pub struct ZSTD_blockState_t {
    pub prevCBlock: *mut ZSTD_compressedBlockState_t,
    pub nextCBlock: *mut ZSTD_compressedBlockState_t,
    matchState: [MaybeUninit<u8>; 304],
}

#[repr(C)]
pub struct ZSTD_hufCTablesMetadata_t {
    pub hType: u32,
    pub hufDesBuffer: [u8; 128],
    pub hufDesSize: usize,
}

const FSE_TABLES_BUFFER_SIZE: usize = (53 * 9 + 36 * 9 + 32 * 8 + 7) / 8;

#[repr(C)]
pub struct ZSTD_fseCTablesMetadata_t {
    pub llType: u32,
    pub ofType: u32,
    pub mlType: u32,
    pub fseTablesBuffer: [u8; FSE_TABLES_BUFFER_SIZE],
    pub fseTablesSize: usize,
    pub lastCountSize: usize,
}

#[repr(C)]
pub struct ZSTD_entropyCTablesMetadata_t {
    pub hufMetadata: ZSTD_hufCTablesMetadata_t,
    pub fseMetadata: ZSTD_fseCTablesMetadata_t,
}

#[repr(C)]
pub struct ZSTD_symbolEncodingTypeStats_t {
    pub LLtype: u32,
    pub Offtype: u32,
    pub MLtype: u32,
    pub size: usize,
    pub lastCountSize: usize,
    pub longOffsets: c_int,
}

const _: () = {
    assert!(size_of::<ZSTD_Sequence>() == 16);
    assert!(size_of::<SeqCollector>() == 32);
    assert!(offset_of!(ZSTD_CCtx, seqCollector) == 936);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx_params, cParams) == 4);
    assert!(offset_of!(ZSTD_CCtx_params, literalCompressionMode) == 72);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(size_of::<SeqDef>() == 8);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(offset_of!(ZSTD_hufCTables_t, repeatMode) == 2056);
    assert!(offset_of!(ZSTD_fseCTables_t, offcode_repeatMode) == 3540);
    assert!(offset_of!(ZSTD_entropyCTables_t, fse) == 2064);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<ZSTD_compressedBlockState_t>() == 5632);
    assert!(size_of::<ZSTD_blockState_t>() == 320);
    assert!(offset_of!(ZSTD_hufCTablesMetadata_t, hufDesSize) == 136);
    assert!(offset_of!(ZSTD_fseCTablesMetadata_t, fseTablesSize) == 152);
    assert!(offset_of!(ZSTD_fseCTablesMetadata_t, lastCountSize) == 160);
    assert!(offset_of!(ZSTD_entropyCTablesMetadata_t, fseMetadata) == 144);
    assert!(offset_of!(ZSTD_symbolEncodingTypeStats_t, size) == 16);
    assert!(size_of::<ZSTD_symbolEncodingTypeStats_t>() == 40);
};

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(address: *mut c_void);

    fn ZSTD_compressBound(src_size: usize) -> usize;
    fn ZSTD_CCtx_getParameter(
        cctx: *const ZSTD_CCtx,
        parameter: c_int,
        value: *mut c_int,
    ) -> usize;
    fn ZSTD_compress2(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        src_size: usize,
    ) -> usize;

    fn HIST_count_wksp(
        count: *mut u32,
        max_symbol: *mut u32,
        src: *const c_void,
        src_size: usize,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;
    fn HUF_validateCTable(table: *const usize, count: *const u32, max_symbol: u32) -> c_int;
    fn HUF_optimalTableLog(
        max_log: u32,
        src_size: usize,
        max_symbol: u32,
        workspace: *mut c_void,
        workspace_size: usize,
        table: *mut usize,
        count: *const u32,
        flags: c_int,
    ) -> u32;
    fn HUF_buildCTable_wksp(
        table: *mut usize,
        count: *const u32,
        max_symbol: u32,
        max_bits: u32,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;
    fn HUF_estimateCompressedSize(
        table: *const usize,
        count: *const u32,
        max_symbol: u32,
    ) -> usize;
    fn HUF_writeCTable_wksp(
        dst: *mut c_void,
        dst_capacity: usize,
        table: *const usize,
        max_symbol: u32,
        huff_log: u32,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;

    fn ZSTD_buildSequencesStatistics(
        seq_store: *const SeqStore_t,
        nb_seq: usize,
        prev_entropy: *const ZSTD_fseCTables_t,
        next_entropy: *mut ZSTD_fseCTables_t,
        dst: *mut u8,
        dst_end: *const u8,
        strategy: u32,
        count_workspace: *mut u32,
        entropy_workspace: *mut c_void,
        entropy_workspace_size: usize,
    ) -> ZSTD_symbolEncodingTypeStats_t;
}

#[inline]
unsafe fn sequence_count(store: *const SeqStore_t) -> usize {
    (*store).sequences.addr().wrapping_sub((*store).sequencesStart.addr()) / size_of::<SeqDef>()
}

#[inline]
unsafe fn literal_count(store: *const SeqStore_t) -> usize {
    (*store).lit.addr().wrapping_sub((*store).litStart.addr())
}

#[inline]
fn update_repcodes(rep: &mut [u32; 3], off_base: u32, ll0: bool) {
    if off_base > 3 {
        *rep = [off_base - 3, rep[0], rep[1]];
    } else {
        let code = off_base.wrapping_sub(1).wrapping_add(u32::from(ll0));
        if code != 0 {
            let offset = if code == 3 {
                rep[0].wrapping_sub(1)
            } else {
                rep[code as usize]
            };
            *rep = [offset, rep[0], if code >= 2 { rep[1] } else { rep[2] }];
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_copyBlockSequences(
    collector: *mut SeqCollector,
    store: *const SeqStore_t,
    prev_repcodes: *const u32,
) -> usize {
    let input = (*store).sequencesStart;
    let nb_seq = sequence_count(store);
    let nb_lit = literal_count(store);
    let index = (*collector).seqIndex;
    let nb_out = nb_seq.wrapping_add(1);
    if nb_out > (*collector).maxSequences.wrapping_sub(index) {
        return ERROR_DST_SIZE_TOO_SMALL;
    }
    let output = (*collector).seqStart.wrapping_add(index);
    let mut rep = prev_repcodes.cast::<[u32; 3]>().read();
    let mut emitted_literals = 0usize;

    for i in 0..nb_seq {
        let seq = input.add(i);
        let stored_lit = (*seq).litLength;
        let off_base = (*seq).offBase;
        let mut lit_length = u32::from(stored_lit);
        let mut match_length = u32::from((*seq).mlBase) + 3;
        if i == (*store).longLengthPos as usize {
            match (*store).longLengthType {
                1 => lit_length += 0x10000,
                2 => match_length += 0x10000,
                _ => {}
            }
        }

        let (offset, rep_code) = if (1..=3).contains(&off_base) {
            let offset = if lit_length != 0 {
                rep[(off_base - 1) as usize]
            } else if off_base == 3 {
                rep[0].wrapping_sub(1)
            } else {
                rep[off_base as usize]
            };
            (offset, off_base)
        } else {
            (off_base.wrapping_sub(3), 0)
        };
        output.add(i).write(ZSTD_Sequence {
            offset,
            litLength: lit_length,
            matchLength: match_length,
            rep: rep_code,
        });

        // The repcode update uses the stored 16-bit length.
        update_repcodes(&mut rep, off_base, stored_lit == 0);
        emitted_literals = emitted_literals.wrapping_add(lit_length as usize);
    }

    let delimiter = output.add(nb_seq);
    (*delimiter).litLength = nb_lit.wrapping_sub(emitted_literals) as u32;
    (*delimiter).matchLength = 0;
    (*delimiter).offset = 0;
    (*collector).seqIndex = (*collector).seqIndex.wrapping_add(nb_out);
    0
}

#[no_mangle]
pub extern "C" fn ZSTD_sequenceBound(src_size: usize) -> usize {
    (src_size / 3 + 1) + (src_size / 1024 + 1)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_generateSequences(
    cctx: *mut ZSTD_CCtx,
    out_seqs: *mut ZSTD_Sequence,
    out_seqs_size: usize,
    src: *const c_void,
    src_size: usize,
) -> usize {
    let dst_capacity = ZSTD_compressBound(src_size);
    for parameter in [130, 400] {
        let mut value = MaybeUninit::<c_int>::uninit();
        let result = ZSTD_CCtx_getParameter(cctx, parameter, value.as_mut_ptr());
        if is_error(result) {
            return result;
        }
        if value.assume_init() != 0 {
            return ERROR_PARAMETER_UNSUPPORTED;
        }
    }

    let dst = malloc(dst_capacity);
    if dst.is_null() {
        return ERROR_MEMORY_ALLOCATION;
    }
    let collector = addr_of_mut!((*cctx).seqCollector);
    collector.write(SeqCollector {
        collectSequences: 1,
        seqStart: out_seqs,
        seqIndex: 0,
        maxSequences: out_seqs_size,
    });

    let result = ZSTD_compress2(cctx, dst, dst_capacity, src, src_size);
    let nb_seq = (*collector).seqIndex;
    free(dst);
    ptr::write_bytes(collector.cast::<u8>(), 0, size_of::<SeqCollector>());
    if is_error(result) {
        result
    } else {
        nb_seq
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_mergeBlockDelimiters(
    sequences: *mut ZSTD_Sequence,
    seqs_size: usize,
) -> usize {
    let mut out = 0;
    for i in 0..seqs_size {
        let seq = sequences.add(i);
        if (*seq).offset == 0 && (*seq).matchLength == 0 {
            if i + 1 < seqs_size {
                let next = seq.add(1);
                (*next).litLength = (*next).litLength.wrapping_add((*seq).litLength);
            }
        } else {
            ptr::copy(seq, sequences.add(out), 1);
            out += 1;
        }
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_isRLE(src: *const u8, length: usize) -> c_int {
    if length <= 1 {
        return 1;
    }
    let value = src.read();
    let word = u64::from(value) * 0x0101_0101_0101_0101;
    let prefix = length & 31;
    let mut i = 0;
    while i + 8 <= prefix {
        if src.add(i).cast::<u64>().read_unaligned() != word {
            return 0;
        }
        i += 8;
    }
    while i < prefix {
        if src.add(i).read() != value {
            return 0;
        }
        i += 1;
    }
    while i < length {
        let p = src.add(i);
        if p.cast::<u64>().read_unaligned() != word
            || p.add(8).cast::<u64>().read_unaligned() != word
            || p.add(16).cast::<u64>().read_unaligned() != word
            || p.add(24).cast::<u64>().read_unaligned() != word
        {
            return 0;
        }
        i += 32;
    }
    1
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_maybeRLE(store: *const SeqStore_t) -> c_int {
    c_int::from(sequence_count(store) < 4 && literal_count(store) < 10)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_blockState_confirmRepcodesAndEntropyTables(
    block_state: *mut ZSTD_blockState_t,
) {
    let previous = (*block_state).prevCBlock;
    (*block_state).prevCBlock = (*block_state).nextCBlock;
    (*block_state).nextCBlock = previous;
}

#[no_mangle]
pub unsafe extern "C" fn writeBlockHeader(
    dst: *mut c_void,
    compressed_size: usize,
    block_size: usize,
    last_block: u32,
) {
    let (block_type, size) = if compressed_size == 1 {
        (1u32, block_size)
    } else {
        (2u32, compressed_size)
    };
    let header = last_block
        .wrapping_add(block_type << 1)
        .wrapping_add((size as u32) << 3);
    let bytes = header.to_le_bytes();
    ptr::copy_nonoverlapping(bytes.as_ptr(), dst.cast::<u8>(), 3);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildBlockEntropyStats_literals(
    src: *mut c_void,
    src_size: usize,
    prev_huf: *const ZSTD_hufCTables_t,
    next_huf: *mut ZSTD_hufCTables_t,
    metadata: *mut ZSTD_hufCTablesMetadata_t,
    literals_compression_disabled: c_int,
    workspace: *mut c_void,
    workspace_size: usize,
    huf_flags: c_int,
) -> usize {
    const COUNT_BYTES: usize = 256 * size_of::<u32>();

    let mut repeat = (*prev_huf).repeatMode;
    ptr::copy(prev_huf, next_huf, 1);
    let min_lit_size = if repeat == REPEAT_VALID { 6 } else { 63 };
    if literals_compression_disabled != 0 || src_size <= min_lit_size {
        (*metadata).hType = SET_BASIC;
        return 0;
    }

    let count = workspace.cast::<u32>();
    let mut max_symbol = 255;
    let largest = HIST_count_wksp(
        count,
        &mut max_symbol,
        src,
        src_size,
        workspace,
        workspace_size,
    );
    if is_error(largest) {
        return largest;
    }
    if largest == src_size {
        (*metadata).hType = SET_RLE;
        return 0;
    }
    if largest <= (src_size >> 7) + 4 {
        (*metadata).hType = SET_BASIC;
        return 0;
    }

    let prev_table = addr_of!((*prev_huf).CTable).cast::<usize>();
    let next_table = addr_of_mut!((*next_huf).CTable).cast::<usize>();
    if repeat == REPEAT_CHECK && HUF_validateCTable(prev_table, count, max_symbol) == 0 {
        repeat = REPEAT_NONE;
    }

    let node_workspace = workspace.cast::<u8>().wrapping_add(COUNT_BYTES).cast::<c_void>();
    let node_workspace_size = workspace_size.wrapping_sub(COUNT_BYTES);
    ptr::write_bytes(next_table, 0, 257);
    let huff_log = HUF_optimalTableLog(
        11,
        src_size,
        max_symbol,
        node_workspace,
        node_workspace_size,
        next_table,
        count,
        huf_flags,
    );
    let max_bits = HUF_buildCTable_wksp(
        next_table,
        count,
        max_symbol,
        huff_log,
        node_workspace,
        node_workspace_size,
    );
    if is_error(max_bits) {
        return max_bits;
    }

    let new_size = HUF_estimateCompressedSize(next_table, count, max_symbol);
    let header_size = HUF_writeCTable_wksp(
        addr_of_mut!((*metadata).hufDesBuffer).cast::<c_void>(),
        128,
        next_table,
        max_symbol,
        max_bits as u32,
        node_workspace,
        node_workspace_size,
    );
    let total_size = header_size.wrapping_add(new_size);
    if repeat != REPEAT_NONE {
        let old_size = HUF_estimateCompressedSize(prev_table, count, max_symbol);
        if old_size < src_size
            && (old_size <= total_size || header_size.wrapping_add(12) >= src_size)
        {
            ptr::copy(prev_huf, next_huf, 1);
            (*metadata).hType = SET_REPEAT;
            return 0;
        }
    }
    if total_size >= src_size {
        ptr::copy(prev_huf, next_huf, 1);
        (*metadata).hType = SET_BASIC;
        return 0;
    }

    (*metadata).hType = SET_COMPRESSED;
    (*next_huf).repeatMode = REPEAT_CHECK;
    header_size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildDummySequencesStatistics(
    next_entropy: *mut ZSTD_fseCTables_t,
) -> ZSTD_symbolEncodingTypeStats_t {
    (*next_entropy).litlength_repeatMode = REPEAT_NONE;
    (*next_entropy).offcode_repeatMode = REPEAT_NONE;
    (*next_entropy).matchlength_repeatMode = REPEAT_NONE;
    ZSTD_symbolEncodingTypeStats_t {
        LLtype: SET_BASIC,
        Offtype: SET_BASIC,
        MLtype: SET_BASIC,
        size: 0,
        lastCountSize: 0,
        longOffsets: 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildBlockEntropyStats_sequences(
    store: *const SeqStore_t,
    prev_entropy: *const ZSTD_fseCTables_t,
    next_entropy: *mut ZSTD_fseCTables_t,
    params: *const ZSTD_CCtx_params,
    metadata: *mut ZSTD_fseCTablesMetadata_t,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    const COUNT_ENTRIES: usize = 53;
    let strategy = (*params).cParams.strategy;
    let nb_seq = sequence_count(store);
    let stats = if nb_seq == 0 {
        ZSTD_buildDummySequencesStatistics(next_entropy)
    } else {
        let dst = addr_of_mut!((*metadata).fseTablesBuffer).cast::<u8>();
        let count = workspace.cast::<u32>();
        ZSTD_buildSequencesStatistics(
            store,
            nb_seq,
            prev_entropy,
            next_entropy,
            dst,
            dst.add(FSE_TABLES_BUFFER_SIZE),
            strategy,
            count,
            count.wrapping_add(COUNT_ENTRIES).cast::<c_void>(),
            workspace_size.wrapping_sub(COUNT_ENTRIES * size_of::<u32>()),
        )
    };
    if is_error(stats.size) {
        return stats.size;
    }
    (*metadata).llType = stats.LLtype;
    (*metadata).ofType = stats.Offtype;
    (*metadata).mlType = stats.MLtype;
    (*metadata).lastCountSize = stats.lastCountSize;
    stats.size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_buildBlockEntropyStats(
    store: *const SeqStore_t,
    prev_entropy: *const ZSTD_entropyCTables_t,
    next_entropy: *mut ZSTD_entropyCTables_t,
    params: *const ZSTD_CCtx_params,
    metadata: *mut ZSTD_entropyCTablesMetadata_t,
    workspace: *mut c_void,
    workspace_size: usize,
) -> usize {
    let strategy = (*params).cParams.strategy;
    let huf_flags = if strategy >= 8 { 1 << 1 } else { 0 };
    let literals_disabled = match (*params).literalCompressionMode {
        1 => false,
        2 => true,
        _ => strategy == 1 && (*params).cParams.targetLength > 0,
    };

    let huf_metadata = addr_of_mut!((*metadata).hufMetadata);
    let huf_size = ZSTD_buildBlockEntropyStats_literals(
        (*store).litStart.cast::<c_void>(),
        literal_count(store),
        addr_of!((*prev_entropy).huf),
        addr_of_mut!((*next_entropy).huf),
        huf_metadata,
        c_int::from(literals_disabled),
        workspace,
        workspace_size,
        huf_flags,
    );
    (*huf_metadata).hufDesSize = huf_size;
    if is_error(huf_size) {
        return huf_size;
    }

    let fse_metadata = addr_of_mut!((*metadata).fseMetadata);
    let fse_size = ZSTD_buildBlockEntropyStats_sequences(
        store,
        addr_of!((*prev_entropy).fse),
        addr_of_mut!((*next_entropy).fse),
        params,
        fse_metadata,
        workspace,
        workspace_size,
    );
    (*fse_metadata).fseTablesSize = fse_size;
    if is_error(fse_size) {
        return fse_size;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_estimateBlockSize_literal(
    literals: *const u8,
    lit_size: usize,
    huf: *const ZSTD_hufCTables_t,
    metadata: *const ZSTD_hufCTablesMetadata_t,
    workspace: *mut c_void,
    workspace_size: usize,
    write_entropy: c_int,
) -> usize {
    match (*metadata).hType {
        SET_BASIC => lit_size,
        SET_RLE => 1,
        SET_COMPRESSED | SET_REPEAT => {
            let count = workspace.cast::<u32>();
            let mut max_symbol = 255;
            let largest = HIST_count_wksp(
                count,
                &mut max_symbol,
                literals.cast::<c_void>(),
                lit_size,
                workspace,
                workspace_size,
            );
            if is_error(largest) {
                return lit_size;
            }

            let mut estimate =
                HUF_estimateCompressedSize(addr_of!((*huf).CTable).cast(), count, max_symbol);
            if write_entropy != 0 {
                estimate = estimate.wrapping_add((*metadata).hufDesSize);
            }
            if lit_size >= 256 {
                estimate = estimate.wrapping_add(6);
            }
            let header_size = 3 + (lit_size >= 1024) as usize + (lit_size >= 16384) as usize;
            estimate.wrapping_add(header_size)
        }
        _ => 0,
    }
}
