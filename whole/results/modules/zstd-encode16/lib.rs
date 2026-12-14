#![crate_type = "staticlib"]
#![allow(non_snake_case, non_camel_case_types)]

use std::arch::x86_64::{__m128i, _mm_loadu_si128, _mm_storeu_si128};
use std::ffi::c_void;
use std::ptr::{addr_of, addr_of_mut, copy_nonoverlapping, write_unaligned};

const BLOCK_HEADER_SIZE: usize = 3;
const BLOCK_SIZE_LIMIT: u64 = 1 << 17;
const MIN_MATCH: usize = 3;
const WILDCOPY_OVERLENGTH: usize = 32;
const DST_TOO_SMALL: usize = 0usize.wrapping_sub(70);
const INVALID_SEQUENCES: usize = 0usize.wrapping_sub(107);
const ERROR_LIMIT: usize = 0usize.wrapping_sub(120);
const NO_DELIMITERS: u32 = 0;
const EXPLICIT_DELIMITERS: u32 = 1;
const PARAM_DISABLE: u32 = 2;
const FSE_REPEAT_CHECK: u32 = 1;
const FSE_REPEAT_VALID: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_SequencePosition {
    pub idx: u32,
    pub posInSequence: u64,
    pub posInSrc: usize,
}

#[repr(C)]
struct SeqDef {
    offBase: u32,
    litLength: u16,
    mlBase: u16,
}

#[repr(C)]
struct SeqStore_t {
    sequencesStart: *mut SeqDef,
    sequences: *mut SeqDef,
    litStart: *mut u8,
    lit: *mut u8,
    llCode: *mut u8,
    mlCode: *mut u8,
    ofCode: *mut u8,
    maxNbSeq: usize,
    maxNbLit: usize,
    longLengthType: u32,
    longLengthPos: u32,
}

#[repr(C)]
struct ZSTD_compressionParameters {
    windowLog: u32,
    chainLog: u32,
    hashLog: u32,
    searchLog: u32,
    minMatch: u32,
    targetLength: u32,
    strategy: u32,
}

type ZSTD_sequenceProducer_F = unsafe extern "C" fn(
    *mut c_void,
    *mut ZSTD_Sequence,
    usize,
    *const c_void,
    usize,
    *const c_void,
    usize,
    i32,
    usize,
) -> usize;

#[repr(C)]
struct ZSTD_CCtx_params {
    format: u32,
    cParams: ZSTD_compressionParameters,
    _before_block_delimiters: [u8; 100],
    blockDelimiters: u32,
    validateSequences: i32,
    _before_ext_seq_prod_func: [u8; 68],
    extSeqProdFunc: Option<ZSTD_sequenceProducer_F>,
    searchForExternalRepcodes: u32,
}

#[repr(C)]
struct ZSTD_hufCTables_t {
    CTable: [usize; 257],
    repeatMode: u32,
}

#[repr(C)]
struct ZSTD_fseCTables_t {
    offcodeCTable: [u32; 193],
    matchlengthCTable: [u32; 363],
    litlengthCTable: [u32; 329],
    offcode_repeatMode: u32,
    matchlength_repeatMode: u32,
    litlength_repeatMode: u32,
}

#[repr(C)]
struct ZSTD_entropyCTables_t {
    huf: ZSTD_hufCTables_t,
    fse: ZSTD_fseCTables_t,
}

#[repr(C)]
struct ZSTD_compressedBlockState_t {
    entropy: ZSTD_entropyCTables_t,
    rep: [u32; 3],
}

#[repr(C)]
struct ZSTD_blockState_t {
    prevCBlock: *mut ZSTD_compressedBlockState_t,
    nextCBlock: *mut ZSTD_compressedBlockState_t,
    _match_state: [u64; 38],
}

#[repr(C)]
struct ZSTD_CDict {
    dictContent: *const c_void,
    dictContentSize: usize,
    _remaining: [u64; 758],
}

#[repr(C)]
struct ZSTD_prefixDict {
    dict: *const c_void,
    dictSize: usize,
    dictContentType: u32,
}

#[repr(C)]
pub struct ZSTD_CCtx {
    _before_bmi2: [u8; 8],
    bmi2: i32,
    _before_applied_params: [u8; 228],
    appliedParams: ZSTD_CCtx_params,
    _before_block_size_max: [u8; 312],
    blockSizeMax: usize,
    _before_is_first_block: [u8; 184],
    isFirstBlock: i32,
    _before_seq_store: [u8; 4],
    seqStore: SeqStore_t,
    _before_block_state: [u8; 2168],
    blockState: ZSTD_blockState_t,
    tmpWorkspace: *mut c_void,
    tmpWkspSize: usize,
    _before_cdict: [u8; 168],
    cdict: *const ZSTD_CDict,
    prefixDict: ZSTD_prefixDict,
    _remaining: [u64; 192],
}

const _: () = {
    use std::mem::{offset_of, size_of};

    assert!(size_of::<ZSTD_Sequence>() == 16);
    assert!(size_of::<ZSTD_SequencePosition>() == 24);
    assert!(offset_of!(ZSTD_SequencePosition, posInSequence) == 8);
    assert!(offset_of!(ZSTD_SequencePosition, posInSrc) == 16);
    assert!(size_of::<SeqStore_t>() == 80);
    assert!(size_of::<ZSTD_CCtx_params>() == 224);
    assert!(offset_of!(ZSTD_CCtx_params, blockDelimiters) == 132);
    assert!(offset_of!(ZSTD_CCtx_params, extSeqProdFunc) == 208);
    assert!(offset_of!(ZSTD_CCtx_params, searchForExternalRepcodes) == 216);
    assert!(offset_of!(ZSTD_fseCTables_t, offcode_repeatMode) == 3540);
    assert!(offset_of!(ZSTD_entropyCTables_t, fse) == 2064);
    assert!(offset_of!(ZSTD_compressedBlockState_t, rep) == 5616);
    assert!(size_of::<ZSTD_compressedBlockState_t>() == 5632);
    assert!(size_of::<ZSTD_blockState_t>() == 320);
    assert!(size_of::<ZSTD_CDict>() == 6080);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, blockSizeMax) == 776);
    assert!(offset_of!(ZSTD_CCtx, isFirstBlock) == 968);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmpWorkspace) == 3544);
    assert!(offset_of!(ZSTD_CCtx, cdict) == 3728);
    assert!(offset_of!(ZSTD_CCtx, prefixDict) == 3736);
};

pub type ZSTD_SequenceCopier_f = unsafe extern "C" fn(
    *mut ZSTD_CCtx,
    *mut ZSTD_SequencePosition,
    *const ZSTD_Sequence,
    usize,
    *const c_void,
    usize,
    u32,
) -> usize;

extern "C" {
    fn ZSTD_blockState_confirmRepcodesAndEntropyTables(bs: *mut ZSTD_blockState_t);
    fn ZSTD_entropyCompressSeqStore(
        seqStorePtr: *const SeqStore_t,
        prevEntropy: *const ZSTD_entropyCTables_t,
        nextEntropy: *mut ZSTD_entropyCTables_t,
        cctxParams: *const ZSTD_CCtx_params,
        dst: *mut c_void,
        dstCapacity: usize,
        srcSize: usize,
        entropyWorkspace: *mut c_void,
        entropyWkspSize: usize,
        bmi2: i32,
    ) -> usize;
    fn ZSTD_isRLE(src: *const u8, length: usize) -> i32;
    fn ZSTD_maybeRLE(seqStore: *const SeqStore_t) -> i32;
    fn ZSTD_resetSeqStore(ssPtr: *mut SeqStore_t);
    fn ZSTD_storeLastLiterals(seqStorePtr: *mut SeqStore_t, anchor: *const u8, lastLLSize: usize);
    fn ZSTD_validateSequence(
        offBase: u32,
        matchLength: u32,
        minMatch: u32,
        posInSrc: usize,
        windowLog: u32,
        dictSize: usize,
        useSequenceProducer: i32,
    ) -> usize;
}

#[inline]
fn is_error(code: usize) -> bool {
    code > ERROR_LIMIT
}

#[inline]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    _mm_storeu_si128(dst.cast::<__m128i>(), _mm_loadu_si128(src.cast::<__m128i>()));
}

#[inline]
unsafe fn wildcopy(mut dst: *mut u8, mut src: *const u8, len: usize) {
    let end = dst.wrapping_add(len);
    copy16(dst, src);
    if len <= 16 {
        return;
    }
    dst = dst.wrapping_add(16);
    src = src.wrapping_add(16);
    loop {
        copy16(dst, src);
        copy16(dst.wrapping_add(16), src.wrapping_add(16));
        dst = dst.wrapping_add(32);
        src = src.wrapping_add(32);
        if dst.addr() >= end.addr() {
            break;
        }
    }
}

#[inline]
unsafe fn store_seq(
    store: *mut SeqStore_t,
    lit_length: usize,
    mut literals: *const u8,
    lit_limit: *const u8,
    off_base: u32,
    match_length: usize,
) {
    let wild_limit = lit_limit.addr().wrapping_sub(WILDCOPY_OVERLENGTH) as isize;
    let lit_end = literals.wrapping_add(lit_length);
    let mut out = (*store).lit;
    // Use offsets from the block end so that a short block's wild limit
    // can be compared even though it lies before the source allocation.
    let from_limit = |p: *const u8| p.addr().wrapping_sub(lit_limit.addr()) as isize;
    let wild_from_limit = (wild_limit as usize).wrapping_sub(lit_limit.addr()) as isize;

    if from_limit(lit_end) <= wild_from_limit {
        copy16(out, literals);
        if lit_length > 16 {
            wildcopy(out.wrapping_add(16), literals.wrapping_add(16), lit_length - 16);
        }
    } else {
        if from_limit(literals) <= wild_from_limit {
            let n = wild_from_limit.wrapping_sub(from_limit(literals)) as usize;
            wildcopy(out, literals, n);
            out = out.wrapping_add(n);
            literals = literals.wrapping_add(n);
        }
        while from_limit(literals) < from_limit(lit_end) {
            out.write(literals.read());
            out = out.wrapping_add(1);
            literals = literals.wrapping_add(1);
        }
    }
    (*store).lit = (*store).lit.wrapping_add(lit_length);

    let seq = (*store).sequences;
    let ml_base = match_length.wrapping_sub(MIN_MATCH);
    if lit_length > u16::MAX as usize || ml_base > u16::MAX as usize {
        (*store).longLengthPos = (seq.addr().wrapping_sub((*store).sequencesStart.addr())
            / std::mem::size_of::<SeqDef>()) as u32;
        (*store).longLengthType = if ml_base > u16::MAX as usize { 2 } else { 1 };
    }
    seq.write(SeqDef {
        offBase: off_base,
        litLength: lit_length as u16,
        mlBase: ml_base as u16,
    });
    (*store).sequences = seq.wrapping_add(1);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_finalizeOffBase(rawOffset: u32, rep: *const u32, ll0: u32) -> u32 {
    if ll0 == 0 && rawOffset == *rep {
        1
    } else if rawOffset == *rep.add(1) {
        2u32.wrapping_sub(ll0)
    } else if rawOffset == *rep.add(2) {
        3u32.wrapping_sub(ll0)
    } else if ll0 != 0 && rawOffset == (*rep).wrapping_sub(1) {
        3
    } else {
        rawOffset.wrapping_add(3)
    }
}

#[inline]
fn update_rep(rep: &mut [u32; 3], off_base: u32, ll0: u32) {
    if off_base > 3 {
        *rep = [off_base - 3, rep[0], rep[1]];
    } else {
        let code = off_base.wrapping_sub(1).wrapping_add(ll0);
        if code != 0 {
            let offset = if code == 3 {
                rep[0].wrapping_sub(1)
            } else {
                rep[code as usize]
            };
            if code >= 2 {
                rep[2] = rep[1];
            }
            rep[1] = rep[0];
            rep[0] = offset;
        }
    }
}

#[inline]
unsafe fn dict_size(cctx: *const ZSTD_CCtx) -> usize {
    let cdict = (*cctx).cdict;
    if !cdict.is_null() {
        (*cdict).dictContentSize
    } else if !(*cctx).prefixDict.dict.is_null() {
        (*cctx).prefixDict.dictSize
    } else {
        0
    }
}

#[inline]
unsafe fn validate(
    params: *const ZSTD_CCtx_params,
    pos: *mut ZSTD_SequencePosition,
    off_base: u32,
    lit_length: u32,
    match_length: u32,
    dict_size: usize,
) -> usize {
    if (*params).validateSequences == 0 {
        return 0;
    }
    (*pos).posInSrc = (*pos).posInSrc.wrapping_add(lit_length.wrapping_add(match_length) as usize);
    ZSTD_validateSequence(
        off_base,
        match_length,
        (*params).cParams.minMatch,
        (*pos).posInSrc,
        (*params).cParams.windowLog,
        dict_size,
        (*params).extSeqProdFunc.is_some() as i32,
    )
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_transferSequences_wBlockDelim(
    cctx: *mut ZSTD_CCtx,
    seqPos: *mut ZSTD_SequencePosition,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    src: *const c_void,
    blockSize: usize,
    externalRepSearch: u32,
) -> usize {
    let mut idx = (*seqPos).idx;
    let start_idx = idx;
    let mut ip = src.cast::<u8>();
    let iend = ip.wrapping_add(blockSize);
    let params = addr_of!((*cctx).appliedParams);
    let store = addr_of_mut!((*cctx).seqStore);
    let dict_size = dict_size(cctx) as u32 as usize;
    let mut rep = (*(*cctx).blockState.prevCBlock).rep;

    while (idx as usize) < inSeqsSize {
        let seq = *inSeqs.add(idx as usize);
        if seq.matchLength == 0 && seq.offset == 0 {
            break;
        }
        let off_base = if externalRepSearch == PARAM_DISABLE {
            seq.offset.wrapping_add(3)
        } else {
            let ll0 = (seq.litLength == 0) as u32;
            let base = ZSTD_finalizeOffBase(seq.offset, rep.as_ptr(), ll0);
            update_rep(&mut rep, base, ll0);
            base
        };
        let result = validate(params, seqPos, off_base, seq.litLength, seq.matchLength, dict_size);
        if is_error(result) {
            return result;
        }
        if idx.wrapping_sub((*seqPos).idx) as usize >= (*store).maxNbSeq {
            return INVALID_SEQUENCES;
        }
        store_seq(store, seq.litLength as usize, ip, iend, off_base, seq.matchLength as usize);
        ip = ip.wrapping_add(seq.matchLength.wrapping_add(seq.litLength) as usize);
        idx = idx.wrapping_add(1);
    }
    if idx as usize == inSeqsSize {
        return INVALID_SEQUENCES;
    }

    if externalRepSearch == PARAM_DISABLE && idx != start_idx {
        let last = idx.wrapping_sub(1);
        let offset = |i: u32| (*inSeqs.add(i as usize)).offset;
        if last >= start_idx.wrapping_add(2) {
            rep = [offset(last), offset(last.wrapping_sub(1)), offset(last.wrapping_sub(2))];
        } else if last == start_idx.wrapping_add(1) {
            rep = [offset(last), offset(last.wrapping_sub(1)), rep[0]];
        } else {
            rep = [offset(last), rep[0], rep[1]];
        }
    }
    (*(*cctx).blockState.nextCBlock).rep = rep;

    let last_literals = (*inSeqs.add(idx as usize)).litLength as usize;
    if last_literals != 0 {
        ZSTD_storeLastLiterals(store, ip, last_literals);
        ip = ip.wrapping_add(last_literals);
        (*seqPos).posInSrc = (*seqPos).posInSrc.wrapping_add(last_literals);
    }
    if ip != iend {
        return INVALID_SEQUENCES;
    }
    (*seqPos).idx = idx.wrapping_add(1);
    blockSize
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_transferSequences_noDelim(
    cctx: *mut ZSTD_CCtx,
    seqPos: *mut ZSTD_SequencePosition,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    src: *const c_void,
    blockSize: usize,
    _externalRepSearch: u32,
) -> usize {
    let mut idx = (*seqPos).idx;
    let mut start = (*seqPos).posInSequence;
    let mut end = start.wrapping_add(blockSize as u64);
    let dict_size = dict_size(cctx);
    let istart = src.cast::<u8>();
    let mut ip = istart;
    let mut iend = istart.wrapping_add(blockSize);
    let params = addr_of!((*cctx).appliedParams);
    let store = addr_of_mut!((*cctx).seqStore);
    let min_match = (*params).cParams.minMatch;
    let mut rep = (*(*cctx).blockState.prevCBlock).rep;
    let mut bytes_adjustment = 0u32;
    let mut final_match_split = false;

    while end != 0 && (idx as usize) < inSeqsSize && !final_match_split {
        let seq = *inSeqs.add(idx as usize);
        let mut lit_length = seq.litLength;
        let mut match_length = seq.matchLength;
        let seq_length = u64::from(lit_length) + u64::from(match_length);

        if end >= seq_length {
            if start >= u64::from(lit_length) {
                start -= u64::from(lit_length);
                lit_length = 0;
                match_length = match_length.wrapping_sub(start as u32);
            } else {
                lit_length -= start as u32;
            }
            end -= seq_length;
            start = 0;
        } else if end > u64::from(lit_length) {
            lit_length = u64::from(lit_length).saturating_sub(start) as u32;
            let mut first_half = (end.wrapping_sub(start) as u32).wrapping_sub(lit_length);
            if match_length as usize > blockSize && first_half >= min_match {
                let second_half = (seq_length - end) as u32;
                if second_half < min_match {
                    bytes_adjustment = min_match - second_half;
                    end = end.wrapping_sub(u64::from(bytes_adjustment));
                    first_half = first_half.wrapping_sub(bytes_adjustment);
                }
                match_length = first_half;
                final_match_split = true;
            } else {
                bytes_adjustment = (end - u64::from(seq.litLength)) as u32;
                end = u64::from(seq.litLength);
                break;
            }
        } else {
            break;
        }

        let ll0 = (lit_length == 0) as u32;
        let off_base = ZSTD_finalizeOffBase(seq.offset, rep.as_ptr(), ll0);
        update_rep(&mut rep, off_base, ll0);
        let result = validate(params, seqPos, off_base, lit_length, match_length, dict_size);
        if is_error(result) {
            return result;
        }
        if idx.wrapping_sub((*seqPos).idx) as usize >= (*store).maxNbSeq {
            return INVALID_SEQUENCES;
        }
        store_seq(store, lit_length as usize, ip, iend, off_base, match_length as usize);
        ip = ip.wrapping_add(match_length.wrapping_add(lit_length) as usize);
        if !final_match_split {
            idx = idx.wrapping_add(1);
        }
    }

    (*seqPos).idx = idx;
    (*seqPos).posInSequence = end;
    (*(*cctx).blockState.nextCBlock).rep = rep;

    iend = iend.wrapping_sub(bytes_adjustment as usize);
    if ip != iend {
        let last_literals = iend.addr().wrapping_sub(ip.addr()) as u32 as usize;
        ZSTD_storeLastLiterals(store, ip, last_literals);
        (*seqPos).posInSrc = (*seqPos).posInSrc.wrapping_add(last_literals);
    }
    iend.addr().wrapping_sub(istart.addr())
}

#[no_mangle]
pub extern "C" fn ZSTD_selectSequenceCopier(mode: u32) -> ZSTD_SequenceCopier_f {
    if mode == EXPLICIT_DELIMITERS {
        ZSTD_transferSequences_wBlockDelim
    } else {
        ZSTD_transferSequences_noDelim
    }
}

#[no_mangle]
pub unsafe extern "C" fn blockSize_explicitDelimiter(
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    seqPos: ZSTD_SequencePosition,
) -> usize {
    let mut block_size = 0u64;
    for idx in seqPos.idx as usize..inSeqsSize {
        let seq = *inSeqs.add(idx);
        block_size += u64::from(seq.litLength) + u64::from(seq.matchLength);
        if block_size > BLOCK_SIZE_LIMIT {
            return INVALID_SEQUENCES;
        }
        if seq.offset == 0 {
            return if seq.matchLength == 0 {
                block_size as usize
            } else {
                INVALID_SEQUENCES
            };
        }
    }
    INVALID_SEQUENCES
}

#[no_mangle]
pub unsafe extern "C" fn determine_blockSize(
    mode: u32,
    blockSize: usize,
    remaining: usize,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    seqPos: ZSTD_SequencePosition,
) -> usize {
    if mode == NO_DELIMITERS {
        return remaining.min(blockSize);
    }
    let explicit = blockSize_explicitDelimiter(inSeqs, inSeqsSize, seqPos);
    if is_error(explicit) {
        return explicit;
    }
    if explicit > blockSize || explicit > remaining {
        return INVALID_SEQUENCES;
    }
    explicit
}

#[inline]
unsafe fn write_header(dst: *mut u8, kind: u32, size: usize, last: u32) {
    let header = last + (kind << 1) + ((size << 3) as u32);
    write_unaligned(dst.cast::<u16>(), (header as u16).to_le());
    dst.add(2).write((header >> 16) as u8);
}

#[inline]
unsafe fn raw_block(dst: *mut u8, capacity: usize, src: *const u8, size: usize, last: u32) -> usize {
    let total = size.wrapping_add(BLOCK_HEADER_SIZE);
    if total > capacity {
        return DST_TOO_SMALL;
    }
    write_header(dst, 0, size, last);
    if size != 0 {
        copy_nonoverlapping(src, dst.add(BLOCK_HEADER_SIZE), size);
    }
    total
}

#[inline]
unsafe fn rle_block(dst: *mut u8, capacity: usize, literal: u8, size: usize, last: u32) -> usize {
    if capacity < 4 {
        return DST_TOO_SMALL;
    }
    write_header(dst, 1, size, last);
    dst.add(BLOCK_HEADER_SIZE).write(literal);
    4
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSequences_internal(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    mut dstCapacity: usize,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    let mut compressed_size = 0usize;
    let mut remaining = srcSize;
    let mut seq_pos = ZSTD_SequencePosition { idx: 0, posInSequence: 0, posInSrc: 0 };
    let mut ip = src.cast::<u8>();
    let mut op = dst.cast::<u8>();
    let params = addr_of!((*cctx).appliedParams);
    let store = addr_of_mut!((*cctx).seqStore);
    let state = addr_of_mut!((*cctx).blockState);
    let copier = ZSTD_selectSequenceCopier((*params).blockDelimiters);

    if remaining == 0 {
        if dstCapacity < 4 {
            return DST_TOO_SMALL;
        }
        write_unaligned(op.cast::<u32>(), 1u32.to_le());
        return BLOCK_HEADER_SIZE;
    }

    while remaining != 0 {
        let mut block_size = determine_blockSize(
            (*params).blockDelimiters,
            (*cctx).blockSizeMax,
            remaining,
            inSeqs,
            inSeqsSize,
            seq_pos,
        );
        let last = (block_size == remaining) as u32;
        if is_error(block_size) {
            return block_size;
        }

        ZSTD_resetSeqStore(store);
        block_size = copier(
            cctx,
            &mut seq_pos,
            inSeqs,
            inSeqsSize,
            ip.cast(),
            block_size,
            (*params).searchForExternalRepcodes,
        );
        if is_error(block_size) {
            return block_size;
        }

        if block_size < 1 + 1 + BLOCK_HEADER_SIZE + 1 + 1 {
            let written = raw_block(op, dstCapacity, ip, block_size, last);
            if is_error(written) {
                return written;
            }
            compressed_size = compressed_size.wrapping_add(written);
            ip = ip.wrapping_add(block_size);
            op = op.wrapping_add(written);
            remaining = remaining.wrapping_sub(block_size);
            dstCapacity = dstCapacity.wrapping_sub(written);
            continue;
        }

        if dstCapacity < BLOCK_HEADER_SIZE {
            return DST_TOO_SMALL;
        }
        let mut payload_size = ZSTD_entropyCompressSeqStore(
            store,
            addr_of!((*(*state).prevCBlock).entropy),
            addr_of_mut!((*(*state).nextCBlock).entropy),
            params,
            op.add(BLOCK_HEADER_SIZE).cast(),
            dstCapacity - BLOCK_HEADER_SIZE,
            block_size,
            (*cctx).tmpWorkspace,
            (*cctx).tmpWkspSize,
            (*cctx).bmi2,
        );
        if is_error(payload_size) {
            return payload_size;
        }

        if (*cctx).isFirstBlock == 0 && ZSTD_maybeRLE(store) != 0 && ZSTD_isRLE(ip, block_size) != 0 {
            payload_size = 1;
        }

        let written = match payload_size {
            0 => raw_block(op, dstCapacity, ip, block_size, last),
            1 => rle_block(op, dstCapacity, ip.read(), block_size, last),
            _ => {
                ZSTD_blockState_confirmRepcodesAndEntropyTables(state);
                let repeat_mode = addr_of_mut!((*(*state).prevCBlock).entropy.fse.offcode_repeatMode);
                if *repeat_mode == FSE_REPEAT_VALID {
                    *repeat_mode = FSE_REPEAT_CHECK;
                }
                write_header(op, 2, payload_size, last);
                BLOCK_HEADER_SIZE + payload_size
            }
        };
        if is_error(written) {
            return written;
        }
        compressed_size = compressed_size.wrapping_add(written);
        if last != 0 {
            break;
        }

        ip = ip.wrapping_add(block_size);
        op = op.wrapping_add(written);
        remaining = remaining.wrapping_sub(block_size);
        dstCapacity = dstCapacity.wrapping_sub(written);
        (*cctx).isFirstBlock = 0;
    }

    compressed_size
}
