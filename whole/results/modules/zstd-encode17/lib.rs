#![crate_type = "staticlib"]
#![allow(non_snake_case)]

use std::ffi::{c_int, c_void};
use std::mem::{offset_of, size_of};
use std::ptr::{addr_of, addr_of_mut, read_unaligned, write_unaligned};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_Sequence {
    pub offset: u32,
    pub litLength: u32,
    pub matchLength: u32,
    pub rep: u32,
}

#[repr(C)]
pub struct SeqDef {
    pub offBase: u32,
    pub litLength: u16,
    pub mlBase: u16,
}

#[repr(C)]
pub struct BlockSummary {
    pub nbSequences: usize,
    pub blockSize: usize,
    pub litSize: usize,
}

#[repr(C)]
struct SeqStore {
    sequencesStart: *mut SeqDef,
    sequences: *mut SeqDef,
    litStart: *mut u8,
    lit: *mut u8,
    llCode: *mut u8,
    mlCode: *mut u8,
    ofCode: *mut u8,
    maxNbSeq: usize,
    maxNbLit: usize,
    longLengthType: c_int,
    longLengthPos: u32,
}

#[repr(C)]
struct FrameParameters {
    contentSizeFlag: c_int,
    checksumFlag: c_int,
    noDictIDFlag: c_int,
}

#[repr(C, align(8))]
struct CCtxParams {
    _before_fParams: [u8; 32],
    fParams: FrameParameters,
    _before_blockDelimiters: [u8; 88],
    blockDelimiters: c_int,
    validateSequences: c_int,
    _before_searchForExternalRepcodes: [u8; 76],
    searchForExternalRepcodes: c_int,
}

#[repr(C)]
struct Xxh64State {
    total_len: u64,
    v: [u64; 4],
    mem64: [u64; 4],
    memsize: u32,
    reserved32: u32,
    reserved64: u64,
}

#[repr(C)]
struct FseTables {
    offcodeCTable: [u32; 193],
    matchlengthCTable: [u32; 363],
    litlengthCTable: [u32; 329],
    offcode_repeatMode: c_int,
    matchlength_repeatMode: c_int,
    litlength_repeatMode: c_int,
}

#[repr(C)]
struct EntropyTables {
    _huf: [u64; 258],
    fse: FseTables,
}

#[repr(C)]
struct CompressedBlockState {
    entropy: EntropyTables,
    rep: [u32; 3],
}

#[repr(C)]
struct BlockState {
    prevCBlock: *mut CompressedBlockState,
    nextCBlock: *mut CompressedBlockState,
    _matchState: [u64; 38],
}

#[repr(C)]
pub struct ZSTD_CCtx {
    _before_bmi2: [u8; 8],
    bmi2: c_int,
    _before_appliedParams: [u8; 228],
    appliedParams: CCtxParams,
    _before_dictID: [u8; 224],
    dictID: u32,
    _before_blockSizeMax: [u8; 84],
    blockSizeMax: usize,
    _before_xxhState: [u8; 24],
    xxhState: Xxh64State,
    _before_isFirstBlock: [u8; 72],
    isFirstBlock: c_int,
    _initialized: c_int,
    seqStore: SeqStore,
    _before_blockState: [u8; 2168],
    blockState: BlockState,
    tmpWorkspace: *mut c_void,
    tmpWkspSize: usize,
    _tail: [u8; 1736],
}

const _: () = {
    assert!(size_of::<ZSTD_Sequence>() == 16);
    assert!(size_of::<SeqDef>() == 8);
    assert!(size_of::<BlockSummary>() == 24);
    assert!(size_of::<SeqStore>() == 80);
    assert!(size_of::<CCtxParams>() == 224);
    assert!(offset_of!(CCtxParams, fParams) == 32);
    assert!(offset_of!(CCtxParams, blockDelimiters) == 132);
    assert!(offset_of!(CCtxParams, searchForExternalRepcodes) == 216);
    assert!(size_of::<Xxh64State>() == 88);
    assert!(size_of::<BlockState>() == 320);
    assert!(offset_of!(FseTables, offcode_repeatMode) == 3540);
    assert!(offset_of!(EntropyTables, fse) == 2064);
    assert!(offset_of!(CompressedBlockState, rep) == 5616);
    assert!(size_of::<CompressedBlockState>() == 5632);
    assert!(size_of::<ZSTD_CCtx>() == 5296);
    assert!(offset_of!(ZSTD_CCtx, bmi2) == 8);
    assert!(offset_of!(ZSTD_CCtx, appliedParams) == 240);
    assert!(offset_of!(ZSTD_CCtx, dictID) == 688);
    assert!(offset_of!(ZSTD_CCtx, blockSizeMax) == 776);
    assert!(offset_of!(ZSTD_CCtx, xxhState) == 808);
    assert!(offset_of!(ZSTD_CCtx, isFirstBlock) == 968);
    assert!(offset_of!(ZSTD_CCtx, seqStore) == 976);
    assert!(offset_of!(ZSTD_CCtx, blockState) == 3224);
    assert!(offset_of!(ZSTD_CCtx, tmpWorkspace) == 3544);
    assert!(offset_of!(ZSTD_CCtx, tmpWkspSize) == 3552);
};

extern "C" {
    fn ZSTD_CCtx_init_compressStream2(
        cctx: *mut ZSTD_CCtx,
        endOp: c_int,
        inSize: usize,
    ) -> usize;
    fn ZSTD_XXH64_digest(state: *const Xxh64State) -> u64;
    fn ZSTD_XXH64_update(
        state: *mut Xxh64State,
        input: *const c_void,
        length: usize,
    ) -> c_int;
    fn ZSTD_blockState_confirmRepcodesAndEntropyTables(bs: *mut BlockState);
    fn ZSTD_compressSequences_internal(
        cctx: *mut ZSTD_CCtx,
        dst: *mut c_void,
        dstCapacity: usize,
        inSeqs: *const ZSTD_Sequence,
        inSeqsSize: usize,
        src: *const c_void,
        srcSize: usize,
    ) -> usize;
    fn ZSTD_entropyCompressSeqStore_internal(
        dst: *mut c_void,
        dstCapacity: usize,
        literals: *const c_void,
        litSize: usize,
        seqStore: *const SeqStore,
        prevEntropy: *const EntropyTables,
        nextEntropy: *mut EntropyTables,
        params: *const CCtxParams,
        workspace: *mut c_void,
        workspaceSize: usize,
        bmi2: c_int,
    ) -> usize;
    fn ZSTD_finalizeOffBase(rawOffset: u32, rep: *const u32, ll0: u32) -> u32;
    fn ZSTD_resetSeqStore(seqStore: *mut SeqStore);
    fn ZSTD_writeFrameHeader(
        dst: *mut c_void,
        dstCapacity: usize,
        params: *const CCtxParams,
        pledgedSrcSize: u64,
        dictID: u32,
    ) -> usize;
}

const END: c_int = 2;
const PARAM_ENABLE: c_int = 1;
const NO_BLOCK_DELIMITERS: c_int = 0;
const LONG_LITERAL: c_int = 1;
const LONG_MATCH: c_int = 2;
const FSE_REPEAT_CHECK: c_int = 1;
const FSE_REPEAT_VALID: c_int = 2;
const BLOCK_HEADER_SIZE: usize = 3;
const MINMATCH: u32 = 3;

#[inline]
const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

const ERR_FRAME_PARAMETER: usize = error(14);
const ERR_PARAMETER: usize = error(40);
const ERR_UNCOMPRESSED_BLOCK: usize = error(49);
const ERR_WORKSPACE: usize = error(66);
const ERR_DST_SIZE: usize = error(70);
const ERR_SEQUENCES: usize = error(107);

#[inline]
fn is_error(result: usize) -> bool {
    result > error(120)
}

#[inline]
unsafe fn write_le24(dst: *mut u8, value: u32) {
    write_unaligned(dst.cast::<u16>(), (value as u16).to_le());
    dst.add(2).write((value >> 16) as u8);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSequences(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    src: *const c_void,
    srcSize: usize,
) -> usize {
    let init = ZSTD_CCtx_init_compressStream2(cctx, END, srcSize);
    if is_error(init) {
        return init;
    }

    let params = addr_of!((*cctx).appliedParams);
    let header = ZSTD_writeFrameHeader(dst, dstCapacity, params, srcSize as u64, (*cctx).dictID);
    if is_error(header) {
        return header;
    }

    let xxh = addr_of_mut!((*cctx).xxhState);
    if (*params).fParams.checksumFlag != 0 && srcSize != 0 {
        ZSTD_XXH64_update(xxh, src, srcSize);
    }

    let blocks = ZSTD_compressSequences_internal(
        cctx,
        dst.cast::<u8>().add(header).cast(),
        dstCapacity - header,
        inSeqs,
        inSeqsSize,
        src,
        srcSize,
    );
    if is_error(blocks) {
        return blocks;
    }

    let size = header + blocks;
    if (*params).fParams.checksumFlag != 0 {
        let checksum = ZSTD_XXH64_digest(xxh) as u32;
        if dstCapacity - size < 4 {
            return ERR_DST_SIZE;
        }
        write_unaligned(dst.cast::<u8>().add(size).cast::<u32>(), checksum.to_le());
        return size + 4;
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn convertSequences_noRepcodes(
    dstSeqs: *mut SeqDef,
    inSeqs: *const ZSTD_Sequence,
    nbSequences: usize,
) -> usize {
    let mut long_len = 0;
    for i in 0..nbSequences {
        let seq = inSeqs.add(i);
        let dst = dstSeqs.add(i);
        let lit = (*seq).litLength;
        let mlen = (*seq).matchLength;
        (*dst).offBase = (*seq).offset.wrapping_add(3);
        (*dst).litLength = lit as u16;
        (*dst).mlBase = mlen.wrapping_sub(MINMATCH) as u16;

        if mlen > u16::MAX as u32 + MINMATCH {
            long_len = i + 1;
        }
        if lit > u16::MAX as u32 {
            long_len = i.wrapping_add(nbSequences).wrapping_add(1);
        }
    }
    long_len
}

#[inline]
unsafe fn store_seq_only(store: *mut SeqStore, lit: u32, off_base: u32, mlen: u32) {
    let dst = (*store).sequences;
    if lit > u16::MAX as u32 {
        (*store).longLengthType = LONG_LITERAL;
        (*store).longLengthPos = dst.offset_from((*store).sequencesStart) as u32;
    }
    (*dst).litLength = lit as u16;
    (*dst).offBase = off_base;

    let ml_base = (mlen as usize).wrapping_sub(MINMATCH as usize);
    if ml_base > u16::MAX as usize {
        (*store).longLengthType = LONG_MATCH;
        (*store).longLengthPos = dst.offset_from((*store).sequencesStart) as u32;
    }
    (*dst).mlBase = ml_base as u16;
    (*store).sequences = dst.add(1);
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
            *rep = [offset, rep[0], if code >= 2 { rep[1] } else { rep[2] }];
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_convertBlockSequences(
    cctx: *mut ZSTD_CCtx,
    inSeqs: *const ZSTD_Sequence,
    nbSequences: usize,
    repcodeResolution: c_int,
) -> usize {
    let store = addr_of_mut!((*cctx).seqStore);
    if nbSequences == 0 || nbSequences >= (*store).maxNbSeq {
        return ERR_SEQUENCES;
    }

    let bs = addr_of_mut!((*cctx).blockState);
    let mut rep = (*(*bs).prevCBlock).rep;
    let count = nbSequences - 1;

    if repcodeResolution == 0 {
        let start = (*store).sequencesStart;
        let long = convertSequences_noRepcodes(start, inSeqs, count);
        (*store).sequences = start.wrapping_add(count);
        if long != 0 {
            if long <= count {
                (*store).longLengthType = LONG_MATCH;
                (*store).longLengthPos = (long - 1) as u32;
            } else {
                (*store).longLengthType = LONG_LITERAL;
                (*store).longLengthPos = (long - count - 1) as u32;
            }
        }

        match count {
            0 => {}
            1 => rep = [(*inSeqs).offset, rep[0], rep[1]],
            2 => rep = [(*inSeqs.add(1)).offset, (*inSeqs).offset, rep[0]],
            _ => {
                let last = (nbSequences as u32).wrapping_sub(2) as usize;
                rep = [
                    (*inSeqs.add(last)).offset,
                    (*inSeqs.add(last - 1)).offset,
                    (*inSeqs.add(last - 2)).offset,
                ];
            }
        }
    } else {
        for i in 0..count {
            let seq = inSeqs.add(i);
            let lit = (*seq).litLength;
            let ll0 = u32::from(lit == 0);
            let off_base = ZSTD_finalizeOffBase((*seq).offset, rep.as_ptr(), ll0);
            store_seq_only(store, lit, off_base, (*seq).matchLength);
            update_rep(&mut rep, off_base, ll0);
        }
    }

    (*(*bs).nextCBlock).rep = rep;
    0
}

#[no_mangle]
pub extern "C" fn matchLengthHalfIsZero(litMatchLength: u64) -> c_int {
    (litMatchLength <= u32::MAX as u64) as c_int
}

#[inline]
unsafe fn packed_lengths(seq: *const ZSTD_Sequence) -> u64 {
    read_unaligned(seq.cast::<u8>().add(4).cast::<u64>())
}

#[inline]
fn summarize(index: usize, sums: [u64; 4]) -> BlockSummary {
    let total = sums[0]
        .wrapping_add(sums[1])
        .wrapping_add(sums[2])
        .wrapping_add(sums[3]);
    let lit_size = total as u32 as usize;
    BlockSummary {
        nbSequences: index + 1,
        blockSize: lit_size + (total >> 32) as usize,
        litSize: lit_size,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_get1BlockSummary(
    seqs: *const ZSTD_Sequence,
    nbSeqs: usize,
) -> BlockSummary {
    let mut sums = [0u64; 4];
    let mut n = 0;
    while nbSeqs - n >= 4 {
        let a = packed_lengths(seqs.add(n));
        sums[0] = sums[0].wrapping_add(a);
        if matchLengthHalfIsZero(a) != 0 {
            return summarize(n, sums);
        }

        let b = packed_lengths(seqs.add(n + 1));
        sums[1] = sums[1].wrapping_add(b);
        if matchLengthHalfIsZero(b) != 0 {
            return summarize(n + 1, sums);
        }

        let c = packed_lengths(seqs.add(n + 2));
        sums[2] = sums[2].wrapping_add(c);
        if matchLengthHalfIsZero(c) != 0 {
            return summarize(n + 2, sums);
        }

        let d = packed_lengths(seqs.add(n + 3));
        sums[3] = sums[3].wrapping_add(d);
        if matchLengthHalfIsZero(d) != 0 {
            return summarize(n + 3, sums);
        }

        n += 4;
    }

    while n < nbSeqs {
        let packed = packed_lengths(seqs.add(n));
        sums[0] = sums[0].wrapping_add(packed);
        if matchLengthHalfIsZero(packed) != 0 {
            return summarize(n, sums);
        }
        n += 1;
    }

    BlockSummary {
        nbSequences: ERR_SEQUENCES,
        blockSize: 0,
        litSize: 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSequencesAndLiterals_internal(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    mut dstCapacity: usize,
    mut inSeqs: *const ZSTD_Sequence,
    mut nbSequences: usize,
    literals: *const c_void,
    mut litSize: usize,
    srcSize: usize,
) -> usize {
    let mut remaining = srcSize;
    let mut size = 0;
    let mut op = dst.cast::<u8>();
    let mut lp = literals.cast::<u8>();
    let params = addr_of!((*cctx).appliedParams);
    let resolve_repcodes = ((*params).searchForExternalRepcodes == PARAM_ENABLE) as c_int;

    if nbSequences == 0 {
        return ERR_SEQUENCES;
    }
    if nbSequences == 1 && (*inSeqs).litLength == 0 {
        if dstCapacity < BLOCK_HEADER_SIZE {
            return ERR_DST_SIZE;
        }
        write_le24(op, 1);
        op = op.add(BLOCK_HEADER_SIZE);
        dstCapacity -= BLOCK_HEADER_SIZE;
        size += BLOCK_HEADER_SIZE;
    }

    let store = addr_of_mut!((*cctx).seqStore);
    let bs = addr_of_mut!((*cctx).blockState);
    while nbSequences != 0 {
        let block = ZSTD_get1BlockSummary(inSeqs, nbSequences);
        let last_block = block.nbSequences == nbSequences;
        if is_error(block.nbSequences) {
            return block.nbSequences;
        }
        if block.litSize > litSize || block.blockSize > (*cctx).blockSizeMax {
            return ERR_SEQUENCES;
        }

        ZSTD_resetSeqStore(store);
        let conversion = ZSTD_convertBlockSequences(cctx, inSeqs, block.nbSequences, resolve_repcodes);
        if is_error(conversion) {
            return conversion;
        }
        inSeqs = inSeqs.add(block.nbSequences);
        nbSequences -= block.nbSequences;
        remaining = remaining.wrapping_sub(block.blockSize);

        if dstCapacity < BLOCK_HEADER_SIZE {
            return ERR_DST_SIZE;
        }
        let compressed = ZSTD_entropyCompressSeqStore_internal(
            op.add(BLOCK_HEADER_SIZE).cast(),
            dstCapacity - BLOCK_HEADER_SIZE,
            lp.cast(),
            block.litSize,
            store,
            addr_of!((*(*bs).prevCBlock).entropy),
            addr_of_mut!((*(*bs).nextCBlock).entropy),
            params,
            (*cctx).tmpWorkspace,
            (*cctx).tmpWkspSize,
            (*cctx).bmi2,
        );
        if is_error(compressed) {
            return compressed;
        }

        litSize -= block.litSize;
        lp = lp.wrapping_add(block.litSize);
        if compressed == 0 || compressed > (*cctx).blockSizeMax {
            return ERR_UNCOMPRESSED_BLOCK;
        }

        ZSTD_blockState_confirmRepcodesAndEntropyTables(bs);
        let repeat = addr_of_mut!((*(*bs).prevCBlock).entropy.fse.offcode_repeatMode);
        if repeat.read() == FSE_REPEAT_VALID {
            repeat.write(FSE_REPEAT_CHECK);
        }

        let header = ((compressed as u32) << 3) + 4 + u32::from(last_block);
        write_le24(op, header);
        let block_size = BLOCK_HEADER_SIZE + compressed;
        size += block_size;
        op = op.add(block_size);
        dstCapacity -= block_size;
        (*cctx).isFirstBlock = 0;

        if last_block {
            break;
        }
    }

    if litSize != 0 || remaining != 0 {
        return ERR_SEQUENCES;
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_compressSequencesAndLiterals(
    cctx: *mut ZSTD_CCtx,
    dst: *mut c_void,
    dstCapacity: usize,
    inSeqs: *const ZSTD_Sequence,
    inSeqsSize: usize,
    literals: *const c_void,
    litSize: usize,
    litCapacity: usize,
    decompressedSize: usize,
) -> usize {
    if litCapacity < litSize || litCapacity - litSize < 8 {
        return ERR_WORKSPACE;
    }
    let init = ZSTD_CCtx_init_compressStream2(cctx, END, decompressedSize);
    if is_error(init) {
        return init;
    }

    let params = addr_of!((*cctx).appliedParams);
    if (*params).blockDelimiters == NO_BLOCK_DELIMITERS {
        return ERR_FRAME_PARAMETER;
    }
    if (*params).validateSequences != 0 {
        return ERR_PARAMETER;
    }
    if (*params).fParams.checksumFlag != 0 {
        return ERR_FRAME_PARAMETER;
    }

    let header = ZSTD_writeFrameHeader(
        dst,
        dstCapacity,
        params,
        decompressedSize as u64,
        (*cctx).dictID,
    );
    if is_error(header) {
        return header;
    }

    let blocks = ZSTD_compressSequencesAndLiterals_internal(
        cctx,
        dst.cast::<u8>().add(header).cast(),
        dstCapacity - header,
        inSeqs,
        inSeqsSize,
        literals,
        litSize,
        decompressedSize,
    );
    if is_error(blocks) {
        return blocks;
    }
    header + blocks
}
