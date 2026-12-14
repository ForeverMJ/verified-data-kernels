#![crate_type = "cdylib"]
#![allow(non_snake_case)]

use std::ffi::c_void;
use std::ptr;
use std::arch::x86_64::{
    __m128i, _mm_loadu_si128, _mm_prefetch, _mm_storeu_si128, _MM_HINT_T0,
};

#[repr(C)]
pub struct CompressionParameters {
    window_log: u32,
    chain_log: u32,
    hash_log: u32,
    search_log: u32,
    min_match: u32,
    target_length: u32,
    strategy: u32,
}

#[repr(C)]
pub struct LdmParams {
    enable_ldm: u32,
    hash_log: u32,
    bucket_size_log: u32,
    min_match_length: u32,
    hash_rate_log: u32,
    window_log: u32,
}

#[repr(C)]
pub struct RollingHashState {
    rolling: u64,
    stop_mask: u64,
}

#[repr(C)]
pub struct Window {
    next_src: *const u8,
    base: *const u8,
    dict_base: *const u8,
    dict_limit: u32,
    low_limit: u32,
    nb_overflow_corrections: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Entry {
    offset: u32,
    checksum: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MatchCandidate {
    split: *const u8,
    hash: u32,
    checksum: u32,
    bucket: *mut Entry,
}

#[repr(C)]
pub struct LdmState {
    window: Window,
    hash_table: *mut Entry,
    loaded_dict_end: u32,
    bucket_offsets: *mut u8,
    split_indices: [usize; 64],
    match_candidates: [MatchCandidate; 64],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct RawSeq {
    offset: u32,
    lit_length: u32,
    match_length: u32,
}

#[repr(C)]
pub struct RawSeqStore {
    seq: *mut RawSeq,
    pos: usize,
    pos_in_sequence: usize,
    size: usize,
    capacity: usize,
}

#[repr(C)]
struct SeqDef {
    off_base: u32,
    lit_length: u16,
    ml_base: u16,
}

#[repr(C)]
pub struct SeqStore {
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
struct Match {
    off: u32,
    len: u32,
}

#[repr(C)]
struct Optimal {
    price: i32,
    off: u32,
    mlen: u32,
    litlen: u32,
    rep: [u32; 3],
}

#[repr(C)]
struct OptState {
    lit_freq: *mut u32,
    lit_length_freq: *mut u32,
    match_length_freq: *mut u32,
    off_code_freq: *mut u32,
    match_table: *mut Match,
    price_table: *mut Optimal,
    lit_sum: u32,
    lit_length_sum: u32,
    match_length_sum: u32,
    off_code_sum: u32,
    lit_sum_base_price: u32,
    lit_length_sum_base_price: u32,
    match_length_sum_base_price: u32,
    off_code_sum_base_price: u32,
    price_type: u32,
    symbol_costs: *const c_void,
    literal_compression_mode: u32,
}

#[repr(C)]
pub struct MatchState {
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
    force_non_contiguous: i32,
    dedicated_dict_search: i32,
    opt: OptState,
    dict_match_state: *const MatchState,
    c_params: CompressionParameters,
    ldm_seq_store: *const RawSeqStore,
    prefetch_cdict_tables: i32,
    lazy_skipping: i32,
}

type BlockCompressor = unsafe extern "C" fn(
    *mut MatchState, *mut SeqStore, *mut u32, *const c_void, usize,
) -> usize;

extern "C" {
    fn ZSTD_selectBlockCompressor(strategy: u32, row_match_finder: u32, dict_mode: u32)
        -> BlockCompressor;
    fn ZSTD_fillHashTable(ms: *mut MatchState, end: *const c_void, dtlm: u32, tfp: u32);
    fn ZSTD_fillDoubleHashTable(ms: *mut MatchState, end: *const c_void, dtlm: u32, tfp: u32);
}

const PARAM_ENABLE: u32 = 1;
const FAST: u32 = 1;
const DFAST: u32 = 2;
const BTOPT: u32 = 7;
const BTULTRA: u32 = 8;
const DST_SIZE_TOO_SMALL: usize = 0usize.wrapping_sub(70);

const GEAR: [u64; 256] = [
    0xf5b8f72c5f77775c, 0x84935f266b7ac412, 0xb647ada9ca730ccc,
    0xb065bb4b114fb1de, 0x34584e7e8c3a9fd0, 0x4e97e17c6ae26b05,
    0x3a03d743bc99a604, 0xcecd042422c4044f, 0x76de76c58524259e,
    0x9c8528f65badeaca, 0x86563706e2097529, 0x2902475fa375d889,
    0xafb32a9739a5ebe6, 0xce2714da3883e639, 0x21eaf821722e69e,
    0x37b628620b628, 0x49a8d455d88caf5, 0x8556d711e6958140,
    0x4f7ae74fc605c1f, 0x829f0c3468bd3a20, 0x4ffdc885c625179e,
    0x8473de048a3daf1b, 0x51008822b05646b2, 0x69d75d12b2d1cc5f,
    0x8c9d4a19159154bc, 0xc3cc10f4abbd4003, 0xd06ddc1cecb97391,
    0xbe48e6e7ed80302e, 0x3481db31cee03547, 0xacc3f67cdaa1d210,
    0x65cb771d8c7f96cc, 0x8eb27177055723dd, 0xc789950d44cd94be,
    0x934feadc3700b12b, 0x5e485f11edbdf182, 0x1e2e2a46fd64767a,
    0x2969ca71d82efa7c, 0x9d46e9935ebbba2e, 0xe056b67e05e6822b,
    0x94d73f55739d03a0, 0xcd7010bdb69b5a03, 0x455ef9fcd79b82f4,
    0x869cb54a8749c161, 0x38d1a4fa6185d225, 0xb475166f94bbe9bb,
    0xa4143548720959f1, 0x7aed4780ba6b26ba, 0xd0ce264439e02312,
    0x84366d746078d508, 0xa8ce973c72ed17be, 0x21c323a29a430b01,
    0x9962d617e3af80ee, 0xab0ce91d9c8cf75b, 0x530e8ee6d19a4dbc,
    0x2ef68c0cf53f5d72, 0xc03a681640a85506, 0x496e4e9f9c310967,
    0x78580472b59b14a0, 0x273824c23b388577, 0x66bf923ad45cb553,
    0x47ae1a5a2492ba86, 0x35e304569e229659, 0x4765182a46870b6f,
    0x6cbab625e9099412, 0xddac9a2e598522c1, 0x7172086e666624f2,
    0xdf5003ca503b7837, 0x88c0c1db78563d09, 0x58d51865acfc289d,
    0x177671aec65224f1, 0xfb79d8a241e967d7, 0x2be1e101cad9a49a,
    0x6625682f6e29186b, 0x399553457ac06e50, 0x35dffb4c23abb74,
    0x429db2591f54aade, 0xc52802a8037d1009, 0x6acb27381f0b25f3,
    0xf45e2551ee4f823b, 0x8b0ea2d99580c2f7, 0x3bed519cbcb4e1e1,
    0xff452823dbb010a, 0x9d42ed614f3dd267, 0x5b9313c06257c57b,
    0xa114b8008b5e1442, 0xc1fe311c11c13d4b, 0x66e8763ea34c5568,
    0x8b982af1c262f05d, 0xee8876faaa75fbb7, 0x8a62a4d0d172bb2a,
    0xc13d94a3b7449a97, 0x6dbbba9dc15d037c, 0xc786101f1d92e0f1,
    0xd78681a907a0b79b, 0xf61aaf2962c9abb9, 0x2cfd16fcd3cb7ad9,
    0x868c5b6744624d21, 0x25e650899c74ddd7, 0xba042af4a7c37463,
    0x4eb1a539465a3eca, 0xbe09dbf03b05d5ca, 0x774e5a362b5472ba,
    0x47a1221229d183cd, 0x504b0ca18ef5a2df, 0xdffbdfbde2456eb9,
    0x46cd2b2fbee34634, 0xf2aef8fe819d98c3, 0x357f5276d4599d61,
    0x24a5483879c453e3, 0x88026889192b4b9, 0x28da96671782dbec,
    0x4ef37c40588e9aaa, 0x8837b90651bc9fb3, 0xc164f741d3f0e5d6,
    0xbc135a0a704b70ba, 0x69cd868f7622ada, 0xbc37ba89e0b9c0ab,
    0x47c14a01323552f6, 0x4f00794bacee98bb, 0x7107de7d637a69d5,
    0x88af793bb6f2255e, 0xf3c6466b8799b598, 0xc288c616aa7f3b59,
    0x81ca63cf42fca3fd, 0x88d85ace36a2674b, 0xd056bd3792389e7,
    0xe55c396c4e9dd32d, 0xbefb504571e6c0a6, 0x96ab32115e91e8cc,
    0xbf8acb18de8f38d1, 0x66dae58801672606, 0x833b6017872317fb,
    0xb87c16f2d1c92864, 0xdb766a74e58b669c, 0x89659f85c61417be,
    0xc8daad856011ea0c, 0x76a4b565b6fe7eae, 0xa469d085f6237312,
    0xaaf0365683a3e96c, 0x4dbb746f8424f7b8, 0x638755af4e4acc1,
    0x3d7807f5bde64486, 0x17be6d8f5bbb7639, 0x903f0cd44dc35dc,
    0x67b672eafdf1196c, 0xa676ff93ed4c82f1, 0x521d1004c5053d9d,
    0x37ba9ad09ccc9202, 0x84e54d297aacfb51, 0xa0b4b776a143445,
    0x820d471e20b348e, 0x1874383cb83d46dc, 0x97edeec7a1efe11c,
    0xb330e50b1bdc42aa, 0x1dd91955ce70e032, 0xa514cdb88f2939d5,
    0x2791233fd90db9d3, 0x7b670a4cc50f7a9b, 0x77c07d2a05c6dfa5,
    0xe3778b6646d0a6fa, 0xb39c8eda47b56749, 0x933ed448addbef28,
    0xaf846af6ab7d0bf4, 0xe5af208eb666e49, 0x5e6622f73534cd6a,
    0x297daeca42ef5b6e, 0x862daef3d35539a6, 0xe68722498f8e1ea9,
    0x981c53093dc0d572, 0xfa09b0bfbf86fbf5, 0x30b1e96166219f15,
    0x70e7d466bdc4fb83, 0x5a66736e35f2a8e9, 0xcddb59d2b7c1baef,
    0xd6c7d247d26d8996, 0xea4e39eac8de1ba3, 0x539c8bb19fa3aff2,
    0x9f90e4c5fd508d8, 0xa34e5956fbaf3385, 0x2e2f8e151d3ef375,
    0x173691e9b83faec1, 0xb85a8d56bf016379, 0x8382381267408ae3,
    0xb90f901bbdc0096d, 0x7c6ad32933bcec65, 0x76bb5e2f2c8ad595,
    0x390f851a6cf46d28, 0xc3e6064da1c2da72, 0xc52a0c101cfa5389,
    0xd78eaf84a3fbc530, 0x3781b9e2288b997e, 0x73c2f6dea83d05c4,
    0x4228e364c5b5ed7, 0x9d7a3edf0da43911, 0x8edcfeda24686756,
    0x5e7667a7b7a9b3a1, 0x4c4f389fa143791d, 0xb08bc1023da7cddc,
    0x7ab4be3ae529b1cc, 0x754e6132dbe74ff9, 0x71635442a839df45,
    0x2f6fb1643fbe52de, 0x961e0a42cf7a8177, 0xf3b45d83d89ef2ea,
    0xee3de4cf4a6e3e9b, 0xcd6848542c3295e7, 0xe4cee1664c78662f,
    0x9947548b474c68c4, 0x25d73777a5ed8b0b, 0xc915b1d636b7fc,
    0x21c2ba75d9b0d2da, 0x5f6b5dcf608a64a1, 0xdcf333255ff9570c,
    0x633b922418ced4ee, 0xc136dde0b004b34a, 0x58cc83b05d4b2f5a,
    0x5eb424dda28e42d2, 0x62df47369739cd98, 0xb4e0b42485e4ce17,
    0x16e1f0c1f9a8d1e7, 0x8ec3916707560ebf, 0x62ba6e2df2cc9db3,
    0xcbf9f4ff77d83a16, 0x78d9d7d07d2bbcc4, 0xef554ce1e02c41f4,
    0x8d7581127eccf94d, 0xa9b53336cb3c8a05, 0x38c42c0bf45c4f91,
    0x640893cdf4488863, 0x80ec34bc575ea568, 0x39f324f5b48eaa40,
    0xe9d9ed1f8eff527f, 0x9224fc058cc5a214, 0xbaba00b04cfe7741,
    0x309a9f120fcf52af, 0xa558f3ec65626212, 0x424bec8b7adabe2f,
    0x41622513a6aea433, 0xb88da2d5324ca798, 0xd287733b245528a4,
    0x9a44697e6d68aec3, 0x7b1093be2f49bb28, 0x50bbec632e3d8aad,
    0x6cd90723e1ea8283, 0x897b9e7431b02bf3, 0x219efdcb338a7047,
    0x3b0311f0a27c0656, 0xdb17bf91c0db96e7, 0x8cd4fd6b4e85a5b2,
    0xfab071054ba6409d, 0x40d6fe831fa9dfd9, 0xaf358debad7d791e,
    0xeb8d0e25a65e3e58, 0xbbcbd3df14e08580, 0xcf751f27ecdab2b,
    0x2b4da14f2613d8f4,
];

#[inline]
fn distance(end: *const u8, start: *const u8) -> usize {
    (end as usize).wrapping_sub(start as usize)
}

#[inline]
fn gear_init(params: &LdmParams) -> RollingHashState {
    let bits = params.min_match_length.min(64);
    let rate = params.hash_rate_log;
    let mask = 1u64.wrapping_shl(rate).wrapping_sub(1);
    RollingHashState {
        rolling: u32::MAX as u64,
        stop_mask: if rate > 0 && rate <= bits { mask << (bits - rate) } else { mask },
    }
}

#[inline(always)]
fn gear_step(hash: u64, byte: u8) -> u64 {
    (hash << 1).wrapping_add(GEAR[byte as usize])
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_gear_reset(
    state: *mut RollingHashState, data: *const u8, min_match_length: usize,
) {
    let mut hash = (*state).rolling;
    let mut n = 0;
    while min_match_length - n >= 4 {
        hash = gear_step(hash, *data.add(n));
        hash = gear_step(hash, *data.add(n + 1));
        hash = gear_step(hash, *data.add(n + 2));
        hash = gear_step(hash, *data.add(n + 3));
        n += 4;
    }
    while n < min_match_length {
        hash = gear_step(hash, *data.add(n));
        n += 1;
    }
    (*state).rolling = hash;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_gear_feed(
    state: *mut RollingHashState, data: *const u8, size: usize,
    splits: *mut usize, num_splits: *mut u32,
) -> usize {
    let mut hash = (*state).rolling;
    let mask = (*state).stop_mask;
    let mut n = 0;
    macro_rules! step {
        () => {
            hash = gear_step(hash, *data.add(n));
            n += 1;
            if hash & mask == 0 {
                *splits.add(*num_splits as usize) = n;
                *num_splits += 1;
                if *num_splits == 64 {
                    (*state).rolling = hash;
                    return n;
                }
            }
        };
    }
    while size - n >= 4 {
        step!();
        step!();
        step!();
        step!();
    }
    while n < size {
        step!();
    }
    (*state).rolling = hash;
    n
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_adjustParameters(
    params: *mut LdmParams, c_params: *const CompressionParameters,
) {
    let p = &mut *params;
    let c = &*c_params;
    p.window_log = c.window_log;
    if p.hash_rate_log == 0 {
        p.hash_rate_log = if p.hash_log > 0 {
            p.window_log.saturating_sub(p.hash_log)
        } else {
            7u32.wrapping_sub(c.strategy / 3)
        };
    }
    if p.hash_log == 0 {
        p.hash_log = p.window_log.saturating_sub(p.hash_rate_log).clamp(6, 30);
    }
    if p.min_match_length == 0 {
        p.min_match_length = if c.strategy >= BTULTRA { 32 } else { 64 };
    }
    if p.bucket_size_log == 0 {
        p.bucket_size_log = c.strategy.clamp(4, 8);
    }
    p.bucket_size_log = p.bucket_size_log.min(p.hash_log);
}

#[no_mangle]
pub extern "C" fn ZSTD_ldm_getTableSize(params: LdmParams) -> usize {
    if params.enable_ldm != PARAM_ENABLE {
        return 0;
    }
    let bucket_log = params.bucket_size_log.min(params.hash_log);
    let entries = 1usize.wrapping_shl(params.hash_log);
    let buckets = 1usize.wrapping_shl(params.hash_log - bucket_log);
    buckets.wrapping_add(entries.wrapping_mul(std::mem::size_of::<Entry>()))
}

#[no_mangle]
pub extern "C" fn ZSTD_ldm_getMaxNbSeq(params: LdmParams, max_chunk_size: usize) -> usize {
    if params.enable_ldm == PARAM_ENABLE {
        max_chunk_size / params.min_match_length as usize
    } else {
        0
    }
}

const XX_P1: u64 = 11400714785074694791;
const XX_P2: u64 = 14029467366897019727;
const XX_P3: u64 = 1609587929392839161;
const XX_P4: u64 = 9650029242287828579;
const XX_P5: u64 = 2870177450012600261;

#[inline(always)]
fn xx_round(acc: u64, lane: u64) -> u64 {
    acc.wrapping_add(lane.wrapping_mul(XX_P2)).rotate_left(31).wrapping_mul(XX_P1)
}

#[inline]
unsafe fn read64(p: *const u8) -> u64 {
    p.cast::<u64>().read_unaligned()
}

#[inline]
unsafe fn read32(p: *const u8) -> u32 {
    p.cast::<u32>().read_unaligned()
}

#[inline]
unsafe fn read16(p: *const u8) -> u16 {
    p.cast::<u16>().read_unaligned()
}

unsafe fn xxh64_zero(data: *const u8, len: usize) -> u64 {
    let mut n = 0;
    let mut h;
    if len >= 32 {
        let mut v1 = XX_P1.wrapping_add(XX_P2);
        let mut v2 = XX_P2;
        let mut v3 = 0;
        let mut v4 = 0u64.wrapping_sub(XX_P1);
        while len - n >= 32 {
            let p = data.add(n);
            v1 = xx_round(v1, read64(p));
            v2 = xx_round(v2, read64(p.add(8)));
            v3 = xx_round(v3, read64(p.add(16)));
            v4 = xx_round(v4, read64(p.add(24)));
            n += 32;
        }
        h = v1.rotate_left(1).wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12)).wrapping_add(v4.rotate_left(18));
        for v in [v1, v2, v3, v4] {
            h = (h ^ xx_round(0, v)).wrapping_mul(XX_P1).wrapping_add(XX_P4);
        }
    } else {
        h = XX_P5;
    }
    h = h.wrapping_add(len as u64);
    while len - n >= 8 {
        h ^= xx_round(0, read64(data.add(n)));
        h = h.rotate_left(27).wrapping_mul(XX_P1).wrapping_add(XX_P4);
        n += 8;
    }
    if len - n >= 4 {
        h ^= (read32(data.add(n)) as u64).wrapping_mul(XX_P1);
        h = h.rotate_left(23).wrapping_mul(XX_P2).wrapping_add(XX_P3);
        n += 4;
    }
    while n < len {
        h ^= (*data.add(n) as u64).wrapping_mul(XX_P5);
        h = h.rotate_left(11).wrapping_mul(XX_P1);
        n += 1;
    }
    h ^= h >> 33;
    h = h.wrapping_mul(XX_P2);
    h ^= h >> 29;
    h = h.wrapping_mul(XX_P3);
    h ^ (h >> 32)
}

#[inline]
unsafe fn get_bucket(state: *const LdmState, hash: u32, log: u32) -> *mut Entry {
    (*state).hash_table.add((hash as usize) << log)
}

#[inline]
unsafe fn insert_entry(state: *mut LdmState, hash: u32, entry: Entry, log: u32) {
    let slot = (*state).bucket_offsets.add(hash as usize);
    let index = *slot as u32;
    get_bucket(state, hash, log).add(index as usize).write(entry);
    *slot = ((index + 1) & ((1u32 << log) - 1)) as u8;
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_fillHashTable(
    state: *mut LdmState, mut ip: *const u8, iend: *const u8, params: *const LdmParams,
) {
    let p = &*params;
    let min_match = p.min_match_length as usize;
    let mask = (1u32 << (p.hash_log - p.bucket_size_log)) - 1;
    let base = (*state).window.base;
    let start = ip;
    let mut rolling = gear_init(p);
    let splits = ptr::addr_of_mut!((*state).split_indices).cast::<usize>();
    while (ip as usize) < iend as usize {
        let mut count = 0;
        let hashed = ZSTD_ldm_gear_feed(&mut rolling, ip, distance(iend, ip), splits, &mut count);
        for n in 0..count as usize {
            let boundary = ip.add(*splits.add(n));
            if distance(boundary, start) >= min_match {
                let split = boundary.sub(min_match);
                let hash = xxh64_zero(split, min_match);
                insert_entry(
                    state, hash as u32 & mask,
                    Entry { offset: distance(split, base) as u32, checksum: (hash >> 32) as u32 },
                    p.bucket_size_log,
                );
            }
        }
        ip = ip.add(hashed);
    }
}

#[inline]
unsafe fn count_match(input: *const u8, matched: *const u8, limit: usize) -> usize {
    let mut n = 0;
    while limit - n >= 8 {
        let diff = read64(input.add(n)) ^ read64(matched.add(n));
        if diff != 0 {
            return n + (diff.trailing_zeros() as usize >> 3);
        }
        n += 8;
    }
    if limit - n >= 4 && read32(input.add(n)) == read32(matched.add(n)) {
        n += 4;
    }
    if limit - n >= 2 && read16(input.add(n)) == read16(matched.add(n)) {
        n += 2;
    }
    if n < limit && *input.add(n) == *matched.add(n) {
        n += 1;
    }
    n
}

#[inline]
unsafe fn count_two_segments(
    input: *const u8, matched: *const u8, input_end: *const u8,
    match_end: *const u8, prefix: *const u8,
) -> usize {
    let available = distance(input_end, input);
    let first = distance(match_end, matched);
    let n = count_match(input, matched, available.min(first));
    if n == first {
        n + count_match(input.add(n), prefix, available - n)
    } else {
        n
    }
}

#[inline]
unsafe fn count_backwards(
    input: *const u8, anchor: *const u8, matched: *const u8, match_base: *const u8,
) -> usize {
    let max = distance(input, anchor).min(distance(matched, match_base));
    let mut n = 0;
    while n < max && *input.sub(n + 1) == *matched.sub(n + 1) {
        n += 1;
    }
    n
}

#[inline]
unsafe fn count_backwards_two_segments(
    input: *const u8, anchor: *const u8, matched: *const u8, match_base: *const u8,
    dict_start: *const u8, dict_end: *const u8,
) -> usize {
    let n = count_backwards(input, anchor, matched, match_base);
    if matched.wrapping_sub(n) == match_base && match_base != dict_start {
        n + count_backwards(input.sub(n), anchor, dict_end, dict_start)
    } else {
        n
    }
}

unsafe fn generate_sequences_internal(
    state: *mut LdmState, sequences: *mut RawSeqStore, p: &LdmParams,
    src: *const u8, src_size: usize,
) -> usize {
    let min_match = p.min_match_length as usize;
    if src_size < min_match {
        return src_size;
    }

    let dict_limit = (*state).window.dict_limit;
    let ext_dict = (*state).window.low_limit < dict_limit;
    let lowest = if ext_dict { (*state).window.low_limit } else { dict_limit };
    let base = (*state).window.base;
    let dict_base = if ext_dict { (*state).window.dict_base } else { ptr::null() };
    let dict_start = if ext_dict { dict_base.wrapping_add(lowest as usize) } else { ptr::null() };
    let dict_end = if ext_dict { dict_base.wrapping_add(dict_limit as usize) } else { ptr::null() };
    let prefix = base.wrapping_add(dict_limit as usize);
    let bucket_len = 1usize << p.bucket_size_log;
    let mask = (1u32 << (p.hash_log - p.bucket_size_log)) - 1;
    let end = src.wrapping_add(src_size);
    let limit = src_size.saturating_sub(8);
    let mut anchor = src;
    let mut ip = src.wrapping_add(min_match);
    let mut rolling = gear_init(p);
    ZSTD_ldm_gear_reset(&mut rolling, src, min_match);

    let splits = ptr::addr_of_mut!((*state).split_indices).cast::<usize>();
    let candidates = ptr::addr_of_mut!((*state).match_candidates).cast::<MatchCandidate>();

    while distance(ip, src) < limit {
        let mut num_splits = 0;
        let hashed = ZSTD_ldm_gear_feed(
            &mut rolling, ip, limit - distance(ip, src), splits, &mut num_splits,
        );
        let batch_end = ip.add(hashed);
        for n in 0..num_splits as usize {
            let split = ip.add(*splits.add(n)).sub(min_match);
            let full_hash = xxh64_zero(split, min_match);
            let hash = full_hash as u32 & mask;
            let bucket = get_bucket(state, hash, p.bucket_size_log);
            candidates.add(n).write(MatchCandidate {
                split, hash, checksum: (full_hash >> 32) as u32, bucket,
            });
            _mm_prefetch::<_MM_HINT_T0>(bucket.cast());
        }

        let mut next_ip = batch_end;
        for n in 0..num_splits as usize {
            let candidate = candidates.add(n).read();
            let split = candidate.split;
            let new_entry = Entry {
                offset: distance(split, base) as u32,
                checksum: candidate.checksum,
            };
            if (split as usize) < anchor as usize {
                insert_entry(state, candidate.hash, new_entry, p.bucket_size_log);
                continue;
            }

            let mut best_forward = 0;
            let mut best_backward = 0;
            let mut best_total = 0;
            let mut best_offset = 0;
            for slot in 0..bucket_len {
                let entry = candidate.bucket.add(slot).read();
                if entry.checksum != candidate.checksum || entry.offset <= lowest {
                    continue;
                }
                let in_dict = ext_dict && entry.offset < dict_limit;
                let match_base = if in_dict { dict_base } else { base };
                let matched = match_base.wrapping_add(entry.offset as usize);
                let forward = if ext_dict {
                    count_two_segments(
                        split, matched, end, if in_dict { dict_end } else { end }, prefix,
                    )
                } else {
                    count_match(split, matched, distance(end, split))
                };
                if forward < min_match {
                    continue;
                }
                let backward = if ext_dict {
                    count_backwards_two_segments(
                        split, anchor, matched, if in_dict { dict_start } else { prefix },
                        dict_start, dict_end,
                    )
                } else {
                    count_backwards(split, anchor, matched, prefix)
                };
                let total = forward + backward;
                if total > best_total {
                    best_total = total;
                    best_forward = forward;
                    best_backward = backward;
                    best_offset = entry.offset;
                }
            }
            if best_total == 0 {
                insert_entry(state, candidate.hash, new_entry, p.bucket_size_log);
                continue;
            }

            let size = (*sequences).size;
            if size == (*sequences).capacity {
                return DST_SIZE_TOO_SMALL;
            }
            (*sequences).seq.add(size).write(RawSeq {
                offset: new_entry.offset.wrapping_sub(best_offset),
                lit_length: (distance(split, anchor) - best_backward) as u32,
                match_length: best_total as u32,
            });
            (*sequences).size = size + 1;
            insert_entry(state, candidate.hash, new_entry, p.bucket_size_log);

            anchor = split.add(best_forward);
            if (anchor as usize) > batch_end as usize {
                ZSTD_ldm_gear_reset(&mut rolling, anchor.sub(min_match), min_match);
                next_ip = anchor;
                break;
            }
        }
        ip = next_ip;
    }
    distance(end, anchor)
}

#[inline]
unsafe fn correct_overflow(state: *mut LdmState, start: *const u8, max_dist: u32, hash_log: u32) {
    let w = &mut (*state).window;
    // The LDM caller uses cycleLog == 0, so the new index is maxDist + 2.
    let curr = distance(start, w.base) as u32;
    let correction = curr.wrapping_sub(max_dist.max(1).wrapping_add(2));
    w.base = w.base.wrapping_add(correction as usize);
    w.dict_base = w.dict_base.wrapping_add(correction as usize);
    let floor = correction.wrapping_add(2);
    w.low_limit = if w.low_limit < floor { 2 } else { w.low_limit.wrapping_sub(correction) };
    w.dict_limit = if w.dict_limit < floor { 2 } else { w.dict_limit.wrapping_sub(correction) };
    w.nb_overflow_corrections = w.nb_overflow_corrections.wrapping_add(1);

    let table = (*state).hash_table;
    for n in 0..(1usize << hash_log) {
        let entry = table.add(n);
        (*entry).offset = (*entry).offset.saturating_sub(correction);
    }
    (*state).loaded_dict_end = 0;
}

#[inline]
unsafe fn enforce_max_dist(state: *mut LdmState, end: *const u8, max_dist: u32) {
    let w = &mut (*state).window;
    let end_index = distance(end, w.base) as u32;
    if end_index > max_dist.wrapping_add((*state).loaded_dict_end) {
        w.low_limit = w.low_limit.max(end_index - max_dist);
        w.dict_limit = w.dict_limit.max(w.low_limit);
        (*state).loaded_dict_end = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_generateSequences(
    state: *mut LdmState, sequences: *mut RawSeqStore, params: *const LdmParams,
    src: *const c_void, src_size: usize,
) -> usize {
    const CHUNK_SIZE: usize = 1 << 20;
    const OVERFLOW_LIMIT: u32 = 3500 * (1 << 20);
    let p = &*params;
    let max_dist = 1u32 << p.window_log;
    let src = src.cast::<u8>();
    let mut pos = 0;
    let mut leftover = 0usize;
    while pos < src_size && (*sequences).size < (*sequences).capacity {
        let start = src.add(pos);
        let len = (src_size - pos).min(CHUNK_SIZE);
        let end = start.add(len);
        let prev_size = (*sequences).size;
        if distance(end, (*state).window.base) as u32 > OVERFLOW_LIMIT {
            correct_overflow(state, start, max_dist, p.hash_log);
        }
        enforce_max_dist(state, end, max_dist);
        let new_leftover = generate_sequences_internal(state, sequences, p, start, len);
        if new_leftover > 0usize.wrapping_sub(120) {
            return new_leftover;
        }
        if prev_size < (*sequences).size {
            let first = (*sequences).seq.add(prev_size);
            (*first).lit_length = (*first).lit_length.wrapping_add(leftover as u32);
            leftover = new_leftover;
        } else {
            leftover += len;
        }
        pos += len;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_skipSequences(
    store: *mut RawSeqStore, mut src_size: usize, min_match: u32,
) {
    while src_size > 0 && (*store).pos < (*store).size {
        let seq = (*store).seq.add((*store).pos);
        if src_size <= (*seq).lit_length as usize {
            (*seq).lit_length -= src_size as u32;
            return;
        }
        src_size -= (*seq).lit_length as usize;
        (*seq).lit_length = 0;
        if src_size < (*seq).match_length as usize {
            (*seq).match_length -= src_size as u32;
            if (*seq).match_length < min_match {
                if (*store).pos + 1 < (*store).size {
                    let next = seq.add(1);
                    (*next).lit_length = (*next).lit_length.wrapping_add((*seq).match_length);
                }
                (*store).pos += 1;
            }
            return;
        }
        src_size -= (*seq).match_length as usize;
        (*seq).match_length = 0;
        (*store).pos += 1;
    }
}

#[inline]
unsafe fn maybe_split_sequence(store: *mut RawSeqStore, remaining: u32, min_match: u32) -> RawSeq {
    let mut seq = (*store).seq.add((*store).pos).read();
    if remaining >= seq.lit_length.wrapping_add(seq.match_length) {
        (*store).pos += 1;
        return seq;
    }
    if remaining <= seq.lit_length {
        seq.offset = 0;
    } else {
        seq.match_length = remaining - seq.lit_length;
        if seq.match_length < min_match {
            seq.offset = 0;
        }
    }
    ZSTD_ldm_skipSequences(store, remaining as usize, min_match);
    seq
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_skipRawSeqStoreBytes(store: *mut RawSeqStore, nb_bytes: usize) {
    let mut curr = (*store).pos_in_sequence.wrapping_add(nb_bytes) as u32;
    while curr != 0 && (*store).pos < (*store).size {
        let seq = (*store).seq.add((*store).pos).read();
        let length = seq.lit_length.wrapping_add(seq.match_length);
        if curr >= length {
            curr -= length;
            (*store).pos += 1;
        } else {
            (*store).pos_in_sequence = curr as usize;
            break;
        }
    }
    if curr == 0 || (*store).pos == (*store).size {
        (*store).pos_in_sequence = 0;
    }
}

#[inline]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    _mm_storeu_si128(dst.cast::<__m128i>(), _mm_loadu_si128(src.cast::<__m128i>()));
}

#[inline]
unsafe fn wildcopy_literals(dst: *mut u8, src: *const u8, len: usize) {
    copy16(dst, src);
    if len <= 16 {
        return;
    }
    let mut n = 16;
    loop {
        copy16(dst.add(n), src.add(n));
        copy16(dst.add(n + 16), src.add(n + 16));
        n += 32;
        if n >= len {
            break;
        }
    }
}

#[inline]
unsafe fn store_seq(
    store: *mut SeqStore, lit_length: usize, literals: *const u8, lit_limit: *const u8,
    off_base: u32, match_length: usize,
) {
    let dst = (*store).lit;
    let lit_end = literals.wrapping_add(lit_length);
    let available = distance(lit_limit, literals);
    if available >= 32 && lit_length <= available - 32 {
        copy16(dst, literals);
        if lit_length > 16 {
            wildcopy_literals(dst.add(16), literals.add(16), lit_length - 16);
        }
    } else {
        let mut copied = 0;
        if available >= 32 {
            copied = available - 32;
            wildcopy_literals(dst, literals, copied);
        }
        while copied < lit_length {
            *dst.add(copied) = *literals.add(copied);
            copied += 1;
        }
    }
    (*store).lit = dst.wrapping_add(distance(lit_end, literals));

    let seq = (*store).sequences;
    let ml_base = match_length - 3;
    if lit_length > 0xffff || ml_base > 0xffff {
        (*store).long_length_type = if ml_base > 0xffff { 2 } else { 1 };
        (*store).long_length_pos = ((seq as usize).wrapping_sub((*store).sequences_start as usize)
            / std::mem::size_of::<SeqDef>()) as u32;
    }
    seq.write(SeqDef { off_base, lit_length: lit_length as u16, ml_base: ml_base as u16 });
    (*store).sequences = seq.add(1);
}

#[inline]
unsafe fn limit_table_update(ms: *mut MatchState, anchor: *const u8) {
    let curr = distance(anchor, (*ms).window.base) as u32;
    let next = (*ms).next_to_update;
    if curr > next.wrapping_add(1024) {
        (*ms).next_to_update = curr.wrapping_sub(curr.wrapping_sub(next).wrapping_sub(1024).min(512));
    }
}

#[inline]
unsafe fn fill_fast_tables(ms: *mut MatchState, end: *const u8) {
    match (*ms).c_params.strategy {
        FAST => ZSTD_fillHashTable(ms, end.cast(), 0, 0),
        DFAST => ZSTD_fillDoubleHashTable(ms, end.cast(), 0, 0),
        _ => {}
    }
}

#[inline]
unsafe fn dict_mode(ms: *const MatchState) -> u32 {
    if (*ms).window.low_limit < (*ms).window.dict_limit {
        1
    } else if (*ms).dict_match_state.is_null() {
        0
    } else if (*(*ms).dict_match_state).dedicated_dict_search != 0 {
        3
    } else {
        2
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_ldm_blockCompress(
    raw_store: *mut RawSeqStore, ms: *mut MatchState, seq_store: *mut SeqStore,
    rep: *mut u32, use_row_match_finder: u32, src: *const c_void, src_size: usize,
) -> usize {
    let strategy = (*ms).c_params.strategy;
    let min_match = (*ms).c_params.min_match;
    let compressor = ZSTD_selectBlockCompressor(strategy, use_row_match_finder, dict_mode(ms));
    let mut ip = src.cast::<u8>();
    let end = ip.wrapping_add(src_size);
    if strategy >= BTOPT {
        (*ms).ldm_seq_store = raw_store;
        let last_literals = compressor(ms, seq_store, rep, src, src_size);
        ZSTD_ldm_skipRawSeqStoreBytes(raw_store, src_size);
        return last_literals;
    }

    while (*raw_store).pos < (*raw_store).size && (ip as usize) < end as usize {
        let seq = maybe_split_sequence(raw_store, distance(end, ip) as u32, min_match);
        if seq.offset == 0 {
            break;
        }
        limit_table_update(ms, ip);
        fill_fast_tables(ms, ip);
        let new_lit_length = compressor(ms, seq_store, rep, ip.cast(), seq.lit_length as usize);
        ip = ip.add(seq.lit_length as usize);
        *rep.add(2) = *rep.add(1);
        *rep.add(1) = *rep;
        *rep = seq.offset;
        store_seq(
            seq_store, new_lit_length, ip.sub(new_lit_length), end,
            seq.offset.wrapping_add(3), seq.match_length as usize,
        );
        ip = ip.add(seq.match_length as usize);
    }
    limit_table_update(ms, ip);
    fill_fast_tables(ms, ip);
    compressor(ms, seq_store, rep, ip.cast(), distance(end, ip))
}

const FP_BINS: usize = 1 << 10;

#[repr(C)]
struct Fingerprint {
    events: [u32; FP_BINS],
    nb_events: usize,
}

#[repr(C)]
struct FingerprintStats {
    past: Fingerprint,
    new: Fingerprint,
}

#[inline]
unsafe fn events(fp: *const Fingerprint) -> *const u32 {
    fp.cast()
}

#[inline]
unsafe fn events_mut(fp: *mut Fingerprint) -> *mut u32 {
    fp.cast()
}

#[inline(always)]
unsafe fn record_fingerprint<const RATE: usize, const LOG: u32>(
    fp: *mut Fingerprint, src: *const u8, size: usize,
) {
    let bins = events_mut(fp);
    ptr::write_bytes(bins, 0, 1usize << LOG);
    let limit = size - 1;
    let mut n = 0;
    while n < limit {
        let p = src.add(n);
        let hash = if LOG == 8 {
            *p as u32
        } else {
            (read16(p) as u32).wrapping_mul(0x9e3779b9) >> (32 - LOG)
        };
        let bin = bins.add(hash as usize);
        *bin = (*bin).wrapping_add(1);
        n += RATE;
    }
    (*fp).nb_events = limit / RATE;
}

#[inline]
unsafe fn fp_distance(a: *const Fingerprint, b: *const Fingerprint, log: u32) -> u64 {
    let a_bins = events(a);
    let b_bins = events(b);
    let a_total = (*a).nb_events as i64;
    let b_total = (*b).nb_events as i64;
    let mut distance = 0u64;
    for n in 0..(1usize << log) {
        let deviation = *a_bins.add(n) as i64 * b_total - *b_bins.add(n) as i64 * a_total;
        distance += deviation.unsigned_abs();
    }
    distance
}

#[inline]
unsafe fn compare_fingerprints(
    past: *const Fingerprint, new: *const Fingerprint, penalty: u32, log: u32,
) -> bool {
    let p50 = (*past).nb_events as u64 * (*new).nb_events as u64;
    let threshold = p50 * (14 + penalty) as u64 / 16;
    fp_distance(past, new, log) >= threshold
}

#[inline]
unsafe fn merge_events(acc: *mut Fingerprint, new: *const Fingerprint) {
    let dst = events_mut(acc);
    let src = events(new);
    for n in 0..FP_BINS {
        let bin = dst.add(n);
        *bin = (*bin).wrapping_add(*src.add(n));
    }
    (*acc).nb_events += (*new).nb_events;
}

unsafe fn split_by_chunks<const RATE: usize, const LOG: u32>(
    block: *const u8, size: usize, stats: *mut FingerprintStats,
) -> usize {
    const CHUNK: usize = 8 << 10;
    ptr::write_bytes(stats, 0, 1);
    let past = ptr::addr_of_mut!((*stats).past);
    let new = ptr::addr_of_mut!((*stats).new);
    record_fingerprint::<RATE, LOG>(past, block, CHUNK);

    let mut penalty = 3u32;
    let mut pos = CHUNK;
    while pos <= size - CHUNK {
        record_fingerprint::<RATE, LOG>(new, block.add(pos), CHUNK);
        if compare_fingerprints(past, new, penalty, LOG) {
            return pos;
        }
        merge_events(past, new);
        penalty = penalty.saturating_sub(1);
        pos += CHUNK;
    }
    size
}

#[inline]
unsafe fn add_histogram(bins: *mut u32, data: *const u8, len: usize) {
    for n in 0..len {
        let bin = bins.add(*data.add(n) as usize);
        *bin = (*bin).wrapping_add(1);
    }
}

unsafe fn split_from_borders(block: *const u8, size: usize, stats: *mut FingerprintStats) -> usize {
    ptr::write_bytes(stats, 0, 1);
    let past = ptr::addr_of_mut!((*stats).past);
    let new = ptr::addr_of_mut!((*stats).new);
    let middle = stats.cast::<u32>().add(512).cast::<Fingerprint>();
    add_histogram(events_mut(past), block, 512);
    add_histogram(events_mut(new), block.add(size - 512), 512);
    (*past).nb_events = 512;
    (*new).nb_events = 512;
    if !compare_fingerprints(past, new, 0, 8) {
        return size;
    }
    add_histogram(events_mut(middle), block.add(size / 2 - 256), 512);
    (*middle).nb_events = 512;
    let from_begin = fp_distance(past, middle, 8);
    let from_end = fp_distance(new, middle, 8);
    if from_begin.abs_diff(from_end) < 512 * 512 / 3 {
        64 << 10
    } else if from_begin > from_end {
        32 << 10
    } else {
        96 << 10
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_splitBlock(
    block_start: *const c_void, block_size: usize, level: i32,
    workspace: *mut c_void, _wksp_size: usize,
) -> usize {
    let block = block_start.cast::<u8>();
    let stats = workspace.cast::<FingerprintStats>();
    match level {
        0 => split_from_borders(block, block_size, stats),
        1 => split_by_chunks::<43, 8>(block, block_size, stats),
        2 => split_by_chunks::<11, 9>(block, block_size, stats),
        3 => split_by_chunks::<5, 10>(block, block_size, stats),
        4 => split_by_chunks::<1, 10>(block, block_size, stats),
        _ => block_size,
    }
}
