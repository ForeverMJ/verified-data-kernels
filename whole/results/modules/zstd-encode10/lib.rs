#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of};
use std::ptr::{null, write_unaligned};

#[repr(C)]
struct CompressionParameters {
    window_log: u32,
    chain_log: u32,
    hash_log: u32,
    search_log: u32,
    min_match: u32,
    target_length: u32,
    strategy: u32,
}

#[repr(C)]
struct FrameParameters {
    content_size_flag: c_int,
    checksum_flag: c_int,
    no_dict_id_flag: c_int,
}

#[repr(C)]
pub struct ZSTD_CCtx_params {
    format: u32,
    c_params: CompressionParameters,
    f_params: FrameParameters,
    _through_post_block_splitter: [u8; 100],
    pre_block_splitter_level: c_int,
    _remaining_params: [u8; 76],
}

#[repr(C)]
pub struct ZSTD_cwksp {
    workspace: *mut c_void,
    workspace_end: *mut c_void,
    object_end: *mut c_void,
    table_end: *mut c_void,
    table_valid_end: *mut c_void,
    alloc_start: *mut c_void,
    init_once_start: *mut c_void,
    alloc_failed: u8,
    workspace_oversized_duration: c_int,
    phase: u32,
    is_static: u32,
}

#[repr(C)]
struct XXH64_state_t {
    total_len: u64,
    v: [u64; 4],
    mem64: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
struct ZSTD_Sequence {
    offset: u32,
    lit_length: u32,
    match_length: u32,
    rep: u32,
}

#[repr(C)]
struct SeqCollector {
    collect_sequences: c_int,
    seq_start: *mut ZSTD_Sequence,
    seq_index: usize,
    max_sequences: usize,
}

#[repr(C)]
struct SeqDef {
    off_base: u32,
    lit_length: u16,
    ml_base: u16,
}

#[repr(C)]
struct SeqStore_t {
    sequences_start: *mut SeqDef,
    sequences: *mut SeqDef,
    lit_start: *mut u8,
    lit: *mut u8,
    ll_code: *mut u8,
    ml_code: *mut u8,
    of_code: *mut u8,
    max_nb_seq: usize,
    max_nb_lit: usize,
    long_length_type: u32,
    long_length_pos: u32,
}

#[repr(C)]
struct HufTables {
    table: [usize; 257],
    repeat_mode: u32,
}

#[repr(C)]
struct FseTables {
    offcode: [u32; 193],
    matchlength: [u32; 363],
    litlength: [u32; 329],
    offcode_repeat_mode: u32,
    matchlength_repeat_mode: u32,
    litlength_repeat_mode: u32,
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
struct Window {
    next_src: *const u8,
    base: *const u8,
    dict_base: *const u8,
    dict_limit: u32,
    low_limit: u32,
    nb_overflow_corrections: u32,
}

#[repr(C)]
pub struct ZSTD_MatchState_t {
    window: Window,
    loaded_dict_end: u32,
    next_to_update: u32,
    _through_opt: [u8; 200],
    dict_match_state: *const ZSTD_MatchState_t,
    c_params: CompressionParameters,
    ldm_seq_store: *const c_void,
    prefetch_cdict_tables: c_int,
    lazy_skipping: c_int,
}

#[repr(C)]
struct BlockState {
    prev_cblock: *mut CompressedBlockState,
    next_cblock: *mut CompressedBlockState,
    match_state: ZSTD_MatchState_t,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    stage: u32,
    c_params_changed: c_int,
    bmi2: c_int,
    _through_requested_params: [u8; 228],
    applied_params: ZSTD_CCtx_params,
    _through_dict_content_size: [u8; 240],
    workspace: ZSTD_cwksp,
    block_size_max: usize,
    pledged_src_size_plus_one: u64,
    consumed_src_size: u64,
    produced_c_size: u64,
    xxh_state: XXH64_state_t,
    _through_static_size: [u8; 40],
    seq_collector: SeqCollector,
    is_first_block: c_int,
    initialized: c_int,
    seq_store: SeqStore_t,
    _through_extern_seq_store: [u8; 2168],
    block_state: BlockState,
    tmp_workspace: *mut c_void,
    tmp_wksp_size: usize,
    _remaining_context: [u8; 1736],
}

const _: () = {
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, pre_block_splitter_level) == 144);
    assert!(size_of::<ZSTD_cwksp>() == 72);
    assert!(size_of::<XXH64_state_t>() == 88);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(size_of::<EntropyTables>() == 5616);
    assert!(offset_of!(FseTables, offcode_repeat_mode) == 3540);
    assert!(size_of::<ZSTD_MatchState_t>() == 304);
    assert!(offset_of!(ZSTD_MatchState_t, dict_match_state) == 248);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, applied_params) == 240);
    assert!(offset_of!(ZSTD_CCtx, workspace) == 704);
    assert!(offset_of!(ZSTD_CCtx, xxh_state) == 808);
    assert!(offset_of!(ZSTD_CCtx, seq_collector) == 936);
    assert!(offset_of!(ZSTD_CCtx, seq_store) == 976);
    assert!(offset_of!(ZSTD_CCtx, block_state) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmp_workspace) == 3544);
};

extern "C" {
    fn ZSTD_XXH64_update(state: *mut XXH64_state_t, src: *const c_void, size: usize) -> u32;
    fn ZSTD_blockSplitterEnabled(params: *mut ZSTD_CCtx_params) -> c_int;
    fn ZSTD_blockState_confirmRepcodesAndEntropyTables(state: *mut BlockState);
    fn ZSTD_buildSeqStore(cctx: *mut ZSTD_CCtx, src: *const c_void, src_size: usize) -> usize;
    fn ZSTD_compressBlock_splitBlock_internal(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        block_size: usize,
        last_block: u32,
        nb_seq: u32,
    ) -> usize;
    fn ZSTD_compressSuperBlock(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dst_capacity: usize,
        src: *const c_void,
        src_size: usize,
        last_block: u32,
    ) -> usize;
    fn ZSTD_copyBlockSequences(
        collector: *mut SeqCollector,
        store: *const SeqStore_t,
        prev_repcodes: *const u32,
    ) -> usize;
    fn ZSTD_cycleLog(chain_log: u32, strategy: u32) -> u32;
    fn ZSTD_entropyCompressSeqStore(
        store: *const SeqStore_t,
        prev_entropy: *const EntropyTables,
        next_entropy: *mut EntropyTables,
        params: *const ZSTD_CCtx_params,
        dst: *mut c_void,
        dst_capacity: usize,
        src_size: usize,
        workspace: *mut c_void,
        workspace_size: usize,
        bmi2: c_int,
    ) -> usize;
    fn ZSTD_getSeqStore(cctx: *const ZSTD_CCtx) -> *const SeqStore_t;
    fn ZSTD_isRLE(src: *const u8, size: usize) -> c_int;
    fn ZSTD_maybeRLE(store: *const SeqStore_t) -> c_int;
    fn ZSTD_reduceIndex(
        ms: *mut ZSTD_MatchState_t,
        params: *const ZSTD_CCtx_params,
        correction: u32,
    );
    fn ZSTD_splitBlock(
        src: *const c_void,
        block_size: usize,
        level: c_int,
        workspace: *mut c_void,
        workspace_size: usize,
    ) -> usize;
    fn ZSTD_useTargetCBlockSize(params: *const ZSTD_CCtx_params) -> c_int;
    fn memcpy(dst: *mut c_void, src: *const c_void, size: usize) -> *mut c_void;
}

const BLOCK_HEADER_SIZE: usize = 3;
const BLOCK_SIZE_MAX: usize = 128 * 1024;
const BSS_COMPRESS: usize = 0;
const BSS_NO_COMPRESS: usize = 1;
const DST_TOO_SMALL: usize = 0usize.wrapping_sub(70);
const SEQUENCE_PRODUCER_FAILED: usize = 0usize.wrapping_sub(106);

#[inline]
fn is_error(result: usize) -> bool {
    result > 0usize.wrapping_sub(120)
}

#[inline]
unsafe fn write_le24(dst: *mut u8, value: u32) {
    write_unaligned(dst.cast::<u16>(), (value as u16).to_le());
    dst.add(2).write((value >> 16) as u8);
}

#[inline]
unsafe fn raw_block(
    dst: *mut c_void,
    capacity: usize,
    src: *const c_void,
    size: usize,
    last_block: u32,
) -> usize {
    let total = size.wrapping_add(BLOCK_HEADER_SIZE);
    if total > capacity {
        return DST_TOO_SMALL;
    }
    write_le24(dst.cast(), last_block.wrapping_add((size as u32) << 3));
    if size != 0 {
        memcpy(dst.cast::<u8>().add(BLOCK_HEADER_SIZE).cast(), src, size);
    }
    total
}

#[inline]
unsafe fn rle_block(
    dst: *mut c_void,
    capacity: usize,
    byte: u8,
    size: usize,
    last_block: u32,
) -> usize {
    if capacity < 4 {
        return DST_TOO_SMALL;
    }
    let op = dst.cast::<u8>();
    write_le24(op, last_block.wrapping_add(2).wrapping_add((size as u32) << 3));
    op.add(3).write(byte);
    4
}

#[inline]
unsafe fn downgrade_offcode_repeat(cctx: *mut ZSTD_CCtx) {
    let prev = (*cctx).block_state.prev_cblock;
    if (*prev).entropy.fse.offcode_repeat_mode == 2 {
        (*prev).entropy.fse.offcode_repeat_mode = 1;
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_splitBlock(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    last_block: u32,
) -> usize {
    let bss = ZSTD_buildSeqStore(cctx, src, src_size);
    if is_error(bss) {
        return bss;
    }
    if bss == BSS_NO_COMPRESS {
        downgrade_offcode_repeat(cctx);
        if (*cctx).seq_collector.collect_sequences != 0 {
            return SEQUENCE_PRODUCER_FAILED;
        }
        return raw_block(dst, dst_capacity, src, src_size, last_block);
    }

    let nb_seq = ((*cctx).seq_store.sequences as usize)
        .wrapping_sub((*cctx).seq_store.sequences_start as usize)
        / size_of::<SeqDef>();
    ZSTD_compressBlock_splitBlock_internal(
        cctx, dst, dst_capacity, src, src_size, last_block, nb_seq as u32,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_internal(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    frame: u32,
) -> usize {
    let bss = ZSTD_buildSeqStore(cctx, src, src_size);
    if is_error(bss) {
        return bss;
    }
    if bss == BSS_NO_COMPRESS {
        if (*cctx).seq_collector.collect_sequences != 0 {
            return SEQUENCE_PRODUCER_FAILED;
        }
        downgrade_offcode_repeat(cctx);
        return 0;
    }

    let prev = (*cctx).block_state.prev_cblock;
    if (*cctx).seq_collector.collect_sequences != 0 {
        let store = ZSTD_getSeqStore(cctx);
        let result = ZSTD_copyBlockSequences(
            &raw mut (*cctx).seq_collector,
            store,
            (&raw const (*prev).rep).cast(),
        );
        if is_error(result) {
            return result;
        }
        ZSTD_blockState_confirmRepcodesAndEntropyTables(&raw mut (*cctx).block_state);
        return 0;
    }

    let next = (*cctx).block_state.next_cblock;
    let mut c_size = ZSTD_entropyCompressSeqStore(
        &raw const (*cctx).seq_store,
        &raw const (*prev).entropy,
        &raw mut (*next).entropy,
        &raw const (*cctx).applied_params,
        dst,
        dst_capacity,
        src_size,
        (*cctx).tmp_workspace,
        (*cctx).tmp_wksp_size,
        (*cctx).bmi2,
    );

    if frame != 0
        && (*cctx).is_first_block == 0
        && c_size < 25
        && ZSTD_isRLE(src.cast(), src_size) != 0
    {
        c_size = 1;
        dst.cast::<u8>().write(src.cast::<u8>().read());
    }

    if !is_error(c_size) && c_size > 1 {
        ZSTD_blockState_confirmRepcodesAndEntropyTables(&raw mut (*cctx).block_state);
    }
    downgrade_offcode_repeat(cctx);
    c_size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_targetCBlockSize_body(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    bss: usize,
    last_block: u32,
) -> usize {
    if bss == BSS_COMPRESS {
        if (*cctx).is_first_block == 0
            && ZSTD_maybeRLE(&raw const (*cctx).seq_store) != 0
            && ZSTD_isRLE(src.cast(), src_size) != 0
        {
            return rle_block(dst, dst_capacity, src.cast::<u8>().read(), src_size, last_block);
        }

        let c_size = ZSTD_compressSuperBlock(cctx, dst, dst_capacity, src, src_size, last_block);
        if c_size != DST_TOO_SMALL {
            let strategy = (*cctx).applied_params.c_params.strategy;
            let min_log = if strategy >= 8 { strategy - 1 } else { 6 };
            let min_gain = (src_size >> min_log) + 2;
            let max_c_size = src_size.wrapping_sub(min_gain);
            if is_error(c_size) {
                return c_size;
            }
            if c_size != 0 && c_size < max_c_size.wrapping_add(BLOCK_HEADER_SIZE) {
                ZSTD_blockState_confirmRepcodesAndEntropyTables(&raw mut (*cctx).block_state);
                return c_size;
            }
        }
    }

    raw_block(dst, dst_capacity, src, src_size, last_block)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressBlock_targetCBlockSize(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    last_block: u32,
) -> usize {
    let bss = ZSTD_buildSeqStore(cctx, src, src_size);
    if is_error(bss) {
        return bss;
    }

    let c_size = ZSTD_compressBlock_targetCBlockSize_body(
        cctx, dst, dst_capacity, src, src_size, bss, last_block,
    );
    if !is_error(c_size) {
        downgrade_offcode_repeat(cctx);
    }
    c_size
}

#[inline]
fn window_index(base: *const u8, ptr: *const u8) -> u32 {
    (ptr as usize).wrapping_sub(base as usize) as u32
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_overflowCorrectIfNeeded(
    ms: *mut ZSTD_MatchState_t,
    ws: *mut ZSTD_cwksp,
    params: *const ZSTD_CCtx_params,
    ip: *const c_void,
    iend: *const c_void,
) {
    let cycle_log = ZSTD_cycleLog((*params).c_params.chain_log, (*params).c_params.strategy);
    let max_dist = 1u32 << (*params).c_params.window_log;
    let window = &raw mut (*ms).window;

    if window_index((*window).base, iend.cast()) <= 3500 * (1 << 20) {
        return;
    }

    let cycle_size = 1u32 << cycle_log;
    let curr = window_index((*window).base, ip.cast());
    let current_cycle = curr & (cycle_size - 1);
    let cycle_correction = if current_cycle < 2 { cycle_size.max(2) } else { 0 };
    let new_current = current_cycle
        .wrapping_add(cycle_correction)
        .wrapping_add(max_dist.max(cycle_size));
    let correction = curr.wrapping_sub(new_current);
    let limit_floor = correction.wrapping_add(2);

    (*window).base = (*window).base.wrapping_add(correction as usize);
    (*window).dict_base = (*window).dict_base.wrapping_add(correction as usize);
    (*window).low_limit = if (*window).low_limit < limit_floor {
        2
    } else {
        (*window).low_limit.wrapping_sub(correction)
    };
    (*window).dict_limit = if (*window).dict_limit < limit_floor {
        2
    } else {
        (*window).dict_limit.wrapping_sub(correction)
    };
    (*window).nb_overflow_corrections = (*window).nb_overflow_corrections.wrapping_add(1);

    (*ws).table_valid_end = (*ws).object_end;
    ZSTD_reduceIndex(ms, params, correction);
    if (*ws).table_valid_end.addr() < (*ws).table_end.addr() {
        (*ws).table_valid_end = (*ws).table_end;
    }

    (*ms).next_to_update = (*ms).next_to_update.saturating_sub(correction);
    (*ms).loaded_dict_end = 0;
    (*ms).dict_match_state = null();
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_optimalBlockSize(
    cctx: *mut ZSTD_CCtx,
    src: *const c_void,
    src_size: usize,
    block_size_max: usize,
    split_level: c_int,
    strategy: u32,
    savings: i64,
) -> usize {
    const SPLIT_LEVELS: [c_int; 10] = [0, 0, 1, 2, 2, 3, 3, 4, 4, 4];

    if src_size < BLOCK_SIZE_MAX || block_size_max < BLOCK_SIZE_MAX {
        return src_size.min(block_size_max);
    }
    if savings < 3 || split_level == 1 {
        return BLOCK_SIZE_MAX;
    }

    let level = if split_level == 0 {
        SPLIT_LEVELS[strategy as usize]
    } else {
        split_level.wrapping_sub(2)
    };
    ZSTD_splitBlock(
        src, block_size_max, level, (*cctx).tmp_workspace, (*cctx).tmp_wksp_size,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compress_frameChunk(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    mut dst_capacity: usize,
    src: *const c_void,
    src_size: usize,
    last_frame_chunk: u32,
) -> usize {
    let params = &raw mut (*cctx).applied_params;
    let block_size_max = (*cctx).block_size_max;
    let max_dist = 1u32 << (*params).c_params.window_log;
    let mut savings = ((*cctx).consumed_src_size as i64)
        .wrapping_sub((*cctx).produced_c_size as i64);
    let mut remaining = src_size;
    let mut ip = src.cast::<u8>();
    let mut written = 0usize;

    if (*params).f_params.checksum_flag != 0 && src_size != 0 {
        ZSTD_XXH64_update(&raw mut (*cctx).xxh_state, src, src_size);
    }

    while remaining != 0 {
        let ms = &raw mut (*cctx).block_state.match_state;
        let block_size = ZSTD_optimalBlockSize(
            cctx,
            ip.cast(),
            remaining,
            block_size_max,
            (*params).pre_block_splitter_level,
            (*params).c_params.strategy,
            savings,
        );
        let last_block = last_frame_chunk & u32::from(block_size == remaining);

        if dst_capacity < BLOCK_HEADER_SIZE + 3 {
            return DST_TOO_SMALL;
        }

        let iend = ip.add(block_size);
        ZSTD_overflowCorrectIfNeeded(
            ms, &raw mut (*cctx).workspace, params, ip.cast(), iend.cast(),
        );

        let block_end_idx = window_index((*ms).window.base, iend);
        let loaded_dict_end = (*ms).loaded_dict_end;
        if block_end_idx > loaded_dict_end.wrapping_add(max_dist)
            || loaded_dict_end != (*ms).window.dict_limit
        {
            (*ms).loaded_dict_end = 0;
            (*ms).dict_match_state = null();
        }

        let block_start_idx = window_index((*ms).window.base, ip);
        if block_start_idx > max_dist.wrapping_add((*ms).loaded_dict_end) {
            let new_low_limit = block_start_idx.wrapping_sub(max_dist);
            (*ms).window.low_limit = (*ms).window.low_limit.max(new_low_limit);
            (*ms).window.dict_limit = (*ms).window.dict_limit.max((*ms).window.low_limit);
            (*ms).loaded_dict_end = 0;
            (*ms).dict_match_state = null();
        }
        (*ms).next_to_update = (*ms).next_to_update.max((*ms).window.low_limit);

        let op = dst.cast::<u8>().wrapping_add(written);
        let c_size = if ZSTD_useTargetCBlockSize(params) != 0 {
            ZSTD_compressBlock_targetCBlockSize(
                cctx, op.cast(), dst_capacity, ip.cast(), block_size, last_block,
            )
        } else if ZSTD_blockSplitterEnabled(params) != 0 {
            ZSTD_compressBlock_splitBlock(
                cctx, op.cast(), dst_capacity, ip.cast(), block_size, last_block,
            )
        } else {
            let payload = ZSTD_compressBlock_internal(
                cctx,
                op.wrapping_add(BLOCK_HEADER_SIZE).cast(),
                dst_capacity - BLOCK_HEADER_SIZE,
                ip.cast(),
                block_size,
                1,
            );
            if is_error(payload) {
                return payload;
            }
            if payload == 0 {
                raw_block(op.cast(), dst_capacity, ip.cast(), block_size, last_block)
            } else {
                let header = if payload == 1 {
                    last_block + 2 + ((block_size as u32) << 3)
                } else {
                    last_block + 4 + ((payload as u32) << 3)
                };
                write_le24(op, header);
                payload + BLOCK_HEADER_SIZE
            }
        };

        if is_error(c_size) {
            return c_size;
        }

        savings = savings.wrapping_add((block_size as i64).wrapping_sub(c_size as i64));
        ip = iend;
        remaining -= block_size;
        written = written.wrapping_add(c_size);
        dst_capacity = dst_capacity.wrapping_sub(c_size);
        (*cctx).is_first_block = 0;
    }

    if last_frame_chunk != 0 && written != 0 {
        (*cctx).stage = 3;
    }
    written
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_writeFrameHeader(
    dst: *mut c_void,
    dst_capacity: usize,
    params: *const ZSTD_CCtx_params,
    pledged_src_size: u64,
    dict_id: u32,
) -> usize {
    let dict_code = if (*params).f_params.no_dict_id_flag != 0 {
        0
    } else {
        u8::from(dict_id > 0) + u8::from(dict_id >= 256) + u8::from(dict_id >= 65536)
    };
    let checksum = u8::from((*params).f_params.checksum_flag > 0);
    let window_log = (*params).c_params.window_log;
    let window_size = 1u32 << window_log;
    let content_size = (*params).f_params.content_size_flag != 0;
    let single_segment = content_size && u64::from(window_size) >= pledged_src_size;
    let window_log_byte = (window_log.wrapping_sub(10) << 3) as u8;
    let fcs_code = if content_size {
        u8::from(pledged_src_size >= 256)
            + u8::from(pledged_src_size >= 65536 + 256)
            + u8::from(pledged_src_size >= 0xFFFF_FFFF)
    } else {
        0
    };
    let descriptor = dict_code | (checksum << 2) | (u8::from(single_segment) << 5) | (fcs_code << 6);

    if dst_capacity < 18 {
        return DST_TOO_SMALL;
    }

    let op = dst.cast::<u8>();
    let mut pos = 0;
    if (*params).format == 0 {
        write_unaligned(op.cast::<u32>(), 0xFD2F_B528u32.to_le());
        pos = 4;
    }
    op.add(pos).write(descriptor);
    pos += 1;
    if !single_segment {
        op.add(pos).write(window_log_byte);
        pos += 1;
    }

    match dict_code {
        1 => {
            op.add(pos).write(dict_id as u8);
            pos += 1;
        }
        2 => {
            write_unaligned(op.add(pos).cast::<u16>(), (dict_id as u16).to_le());
            pos += 2;
        }
        3 => {
            write_unaligned(op.add(pos).cast::<u32>(), dict_id.to_le());
            pos += 4;
        }
        _ => {}
    }

    match fcs_code {
        0 if single_segment => {
            op.add(pos).write(pledged_src_size as u8);
            pos += 1;
        }
        1 => {
            write_unaligned(
                op.add(pos).cast::<u16>(),
                ((pledged_src_size - 256) as u16).to_le(),
            );
            pos += 2;
        }
        2 => {
            write_unaligned(op.add(pos).cast::<u32>(), (pledged_src_size as u32).to_le());
            pos += 4;
        }
        3 => {
            write_unaligned(op.add(pos).cast::<u64>(), pledged_src_size.to_le());
            pos += 8;
        }
        _ => {}
    }

    pos
}
