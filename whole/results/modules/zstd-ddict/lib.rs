/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 * All rights reserved.
 *
 * This source code is licensed under both the BSD-style license (found in the
 * LICENSE file in the root directory of this source tree) and the GPLv2 (found
 * in the COPYING file in the root directory of this source tree).
 * You may select, at your option, one of the above-listed licenses.
 */

// Rust 2021, Linux x86-64. Supply ZSTD_loadDEntropy from the separate
// decompression module when linking or loading the cdylib.
#![allow(non_camel_case_types)]

use std::ffi::{c_uint, c_void};
use std::mem::{align_of, offset_of, size_of, MaybeUninit};
use std::ptr;

pub type ZSTD_dictLoadMethod_e = c_uint;
pub type ZSTD_dictContentType_e = c_uint;

const BY_COPY: ZSTD_dictLoadMethod_e = 0;
const BY_REF: ZSTD_dictLoadMethod_e = 1;
const AUTO: ZSTD_dictContentType_e = 0;
const RAW_CONTENT: ZSTD_dictContentType_e = 1;
const FULL_DICT: ZSTD_dictContentType_e = 2;

const DICTIONARY_MAGIC: u32 = 0xEC30_A437;
const HUF_CAPACITY_LOG: u32 = 12;
const DICTIONARY_CORRUPTED: usize = 30;
const PARAMETER_COMBINATION_UNSUPPORTED: usize = 41;
const MEMORY_ALLOCATION: usize = 64;
const MAX_ERROR_CODE: usize = 120;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>,
    pub customFree: Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>,
    pub opaque: *mut c_void,
}

const DEFAULT_MEM: ZSTD_customMem = ZSTD_customMem {
    customAlloc: None,
    customFree: None,
    opaque: ptr::null_mut(),
};

#[repr(C)]
struct ZSTD_entropyDTables_t {
    ll_table: [u32; 1026],
    of_table: [u32; 514],
    ml_table: [u32; 1026],
    huf_table: [u32; 4097],
    rep: [u32; 3],
    workspace: [MaybeUninit<u32>; 157],
}

#[repr(C)]
pub struct ZSTD_DDict {
    dict_buffer: *mut c_void,
    dict_content: *const c_void,
    dict_size: usize,
    dict_header_size: usize,
    entropy: ZSTD_entropyDTables_t,
    dict_id: u32,
    entropy_present: u32,
    c_mem: ZSTD_customMem,
}

#[repr(C, align(8))]
pub struct ZSTD_DCtx {
    storage: [MaybeUninit<u8>; 95984],
}

const DCTX_LL_PTR: usize = 0;
const DCTX_ML_PTR: usize = 8;
const DCTX_OF_PTR: usize = 16;
const DCTX_HUF_PTR: usize = 24;
const DCTX_ENTROPY: usize = 32;
const DCTX_PREVIOUS_DST_END: usize = 29888;
const DCTX_PREFIX_START: usize = 29896;
const DCTX_VIRTUAL_START: usize = 29904;
const DCTX_DICT_END: usize = 29912;
const DCTX_LIT_ENTROPY: usize = 30000;
const DCTX_FSE_ENTROPY: usize = 30004;
const DCTX_DICT_ID: usize = 30200;

const _: () = {
    assert!(size_of::<usize>() == 8);
    assert!(size_of::<c_uint>() == 4);
    assert!(size_of::<ZSTD_customMem>() == 24);
    assert!(size_of::<ZSTD_entropyDTables_t>() == 27292);
    assert!(align_of::<ZSTD_entropyDTables_t>() == 4);
    assert!(offset_of!(ZSTD_entropyDTables_t, ll_table) == 0);
    assert!(offset_of!(ZSTD_entropyDTables_t, of_table) == 4104);
    assert!(offset_of!(ZSTD_entropyDTables_t, ml_table) == 6160);
    assert!(offset_of!(ZSTD_entropyDTables_t, huf_table) == 10264);
    assert!(offset_of!(ZSTD_entropyDTables_t, rep) == 26652);
    assert!(size_of::<ZSTD_DDict>() == 27360);
    assert!(align_of::<ZSTD_DDict>() == 8);
    assert!(offset_of!(ZSTD_DDict, dict_buffer) == 0);
    assert!(offset_of!(ZSTD_DDict, dict_content) == 8);
    assert!(offset_of!(ZSTD_DDict, dict_size) == 16);
    assert!(offset_of!(ZSTD_DDict, dict_header_size) == 24);
    assert!(offset_of!(ZSTD_DDict, entropy) == 32);
    assert!(offset_of!(ZSTD_DDict, dict_id) == 27324);
    assert!(offset_of!(ZSTD_DDict, entropy_present) == 27328);
    assert!(offset_of!(ZSTD_DDict, c_mem) == 27336);
    assert!(size_of::<ZSTD_DCtx>() == 95984);
};

extern "C" {
    fn ZSTD_loadDEntropy(
        entropy: *mut ZSTD_entropyDTables_t,
        dict: *const c_void,
        dict_size: usize,
    ) -> usize;

    // Use the Linux system allocator for the default C allocation ABI.
    fn malloc(size: usize) -> *mut c_void;
    fn free(allocation: *mut c_void);
}

#[inline]
const fn error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline]
const fn is_error(result: usize) -> bool {
    result > error(MAX_ERROR_CODE)
}

#[inline]
unsafe fn custom_malloc(size: usize, mem: ZSTD_customMem) -> *mut c_void {
    match mem.customAlloc {
        Some(alloc) => alloc(mem.opaque, size),
        None => malloc(size),
    }
}

#[inline]
unsafe fn custom_free(allocation: *mut c_void, mem: ZSTD_customMem) {
    if !allocation.is_null() {
        match mem.customFree {
            Some(dealloc) => dealloc(mem.opaque, allocation),
            None => free(allocation),
        }
    }
}

#[inline]
unsafe fn read_le32(src: *const u8) -> u32 {
    u32::from_le(src.cast::<u32>().read_unaligned())
}

unsafe fn load_entropy_into_ddict(
    ddict: *mut ZSTD_DDict,
    content_type: ZSTD_dictContentType_e,
) -> usize {
    (*ddict).dict_id = 0;
    (*ddict).dict_header_size = 0;
    (*ddict).entropy_present = 0;
    if content_type == RAW_CONTENT {
        return 0;
    }

    let dict_size = (*ddict).dict_size;
    let dict = (*ddict).dict_content;
    if dict_size < 8 || read_le32(dict.cast()) != DICTIONARY_MAGIC {
        return if content_type == FULL_DICT {
            error(DICTIONARY_CORRUPTED)
        } else {
            0
        };
    }

    (*ddict).dict_id = read_le32(dict.cast::<u8>().add(4));
    let header_size = ZSTD_loadDEntropy(ptr::addr_of_mut!((*ddict).entropy), dict, dict_size);
    if is_error(header_size) {
        return error(DICTIONARY_CORRUPTED);
    }
    debug_assert!(header_size <= dict_size);
    (*ddict).dict_header_size = header_size;
    (*ddict).entropy_present = 1;
    0
}

unsafe fn init_ddict(
    ddict: *mut ZSTD_DDict,
    mut dict: *const c_void,
    mut dict_size: usize,
    load_method: ZSTD_dictLoadMethod_e,
    content_type: ZSTD_dictContentType_e,
) -> usize {
    if dict_size == 0 {
        dict = ptr::null();
    }

    if load_method == BY_REF || dict.is_null() {
        (*ddict).dict_buffer = ptr::null_mut();
        (*ddict).dict_content = dict;
        if dict.is_null() {
            dict_size = 0;
        }
    } else {
        let buffer = custom_malloc(dict_size, (*ddict).c_mem);
        (*ddict).dict_buffer = buffer;
        (*ddict).dict_content = buffer.cast_const();
        if buffer.is_null() {
            return error(MEMORY_ALLOCATION);
        }
        ptr::copy_nonoverlapping(dict.cast::<u8>(), buffer.cast::<u8>(), dict_size);
    }

    (*ddict).dict_size = dict_size;
    ptr::addr_of_mut!((*ddict).entropy.huf_table)
        .cast::<u32>()
        .write(HUF_CAPACITY_LOG * 0x0100_0001);
    load_entropy_into_ddict(ddict, content_type)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DDict_dictContent(ddict: *const ZSTD_DDict) -> *const c_void {
    debug_assert!(!ddict.is_null());
    (*ddict).dict_content
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_DDict_dictSize(ddict: *const ZSTD_DDict) -> usize {
    debug_assert!(!ddict.is_null());
    (*ddict).dict_size
}

#[inline]
unsafe fn write_dctx<T>(dctx: *mut ZSTD_DCtx, offset: usize, value: T) {
    dctx.cast::<u8>().add(offset).cast::<T>().write(value);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_copyDDictParameters(dctx: *mut ZSTD_DCtx, ddict: *const ZSTD_DDict) {
    debug_assert!(!dctx.is_null());
    debug_assert!(!ddict.is_null());

    let dict = (*ddict).dict_content;
    let header_size = (*ddict).dict_header_size;
    let dict_size = (*ddict).dict_size;
    let content = if header_size != 0 {
        dict.cast::<u8>().add(header_size).cast::<c_void>()
    } else {
        dict
    };
    let dict_end = if dict_size != 0 {
        dict.cast::<u8>().add(dict_size).cast::<c_void>()
    } else {
        dict
    };

    write_dctx(dctx, DCTX_DICT_ID, (*ddict).dict_id);
    write_dctx(dctx, DCTX_PREFIX_START, content);
    write_dctx(dctx, DCTX_VIRTUAL_START, content);
    write_dctx(dctx, DCTX_DICT_END, dict_end);
    write_dctx(dctx, DCTX_PREVIOUS_DST_END, dict_end);

    let entropy_present = u32::from((*ddict).entropy_present != 0);
    write_dctx(dctx, DCTX_LIT_ENTROPY, entropy_present);
    write_dctx(dctx, DCTX_FSE_ENTROPY, entropy_present);
    if entropy_present != 0 {
        let entropy = ptr::addr_of!((*ddict).entropy);
        write_dctx(dctx, DCTX_LL_PTR, ptr::addr_of!((*entropy).ll_table).cast::<u32>());
        write_dctx(dctx, DCTX_ML_PTR, ptr::addr_of!((*entropy).ml_table).cast::<u32>());
        write_dctx(dctx, DCTX_OF_PTR, ptr::addr_of!((*entropy).of_table).cast::<u32>());
        write_dctx(dctx, DCTX_HUF_PTR, ptr::addr_of!((*entropy).huf_table).cast::<u32>());
        let dst_rep = dctx
            .cast::<u8>()
            .add(DCTX_ENTROPY + offset_of!(ZSTD_entropyDTables_t, rep))
            .cast::<u32>();
        ptr::copy_nonoverlapping(ptr::addr_of!((*entropy).rep).cast::<u32>(), dst_rep, 3);
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDDict_advanced_internal(
    ddict_ptr: *mut *mut ZSTD_DDict,
    dict: *const c_void,
    dict_size: usize,
    load_method: ZSTD_dictLoadMethod_e,
    content_type: ZSTD_dictContentType_e,
    custom_mem: ZSTD_customMem,
) -> usize {
    ddict_ptr.write(ptr::null_mut());
    if custom_mem.customAlloc.is_some() != custom_mem.customFree.is_some() {
        return error(PARAMETER_COMBINATION_UNSUPPORTED);
    }

    let ddict = custom_malloc(size_of::<ZSTD_DDict>(), custom_mem).cast::<ZSTD_DDict>();
    if ddict.is_null() {
        return error(MEMORY_ALLOCATION);
    }
    (*ddict).c_mem = custom_mem;
    let result = init_ddict(ddict, dict, dict_size, load_method, content_type);
    if is_error(result) {
        ZSTD_freeDDict(ddict);
        return result;
    }
    ddict_ptr.write(ddict);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDDict_advanced(
    dict: *const c_void,
    dict_size: usize,
    load_method: ZSTD_dictLoadMethod_e,
    content_type: ZSTD_dictContentType_e,
    custom_mem: ZSTD_customMem,
) -> *mut ZSTD_DDict {
    let mut ddict = ptr::null_mut();
    let result = ZSTD_createDDict_advanced_internal(
        &mut ddict, dict, dict_size, load_method, content_type, custom_mem,
    );
    if is_error(result) {
        ptr::null_mut()
    } else {
        ddict
    }
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDDict(
    dict: *const c_void,
    dict_size: usize,
) -> *mut ZSTD_DDict {
    ZSTD_createDDict_advanced(dict, dict_size, BY_COPY, AUTO, DEFAULT_MEM)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_createDDict_byReference(
    dict: *const c_void,
    dict_size: usize,
) -> *mut ZSTD_DDict {
    ZSTD_createDDict_advanced(dict, dict_size, BY_REF, AUTO, DEFAULT_MEM)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_initStaticDDict(
    workspace: *mut c_void,
    workspace_size: usize,
    mut dict: *const c_void,
    dict_size: usize,
    load_method: ZSTD_dictLoadMethod_e,
    content_type: ZSTD_dictContentType_e,
) -> *const ZSTD_DDict {
    let needed_space = ZSTD_estimateDDictSize(dict_size, load_method);
    if workspace.is_null()
        || (dict.is_null() && dict_size != 0)
        || workspace.addr() & 7 != 0
        || is_error(needed_space)
        || workspace_size < needed_space
    {
        return ptr::null();
    }

    let ddict = workspace.cast::<ZSTD_DDict>();
    if load_method == BY_COPY && dict_size != 0 {
        let local_dict = workspace.cast::<u8>().add(size_of::<ZSTD_DDict>());
        ptr::copy_nonoverlapping(dict.cast::<u8>(), local_dict, dict_size);
        dict = local_dict.cast::<c_void>();
    }

    // The workspace is caller-owned. As upstream, leave c_mem untouched.
    if is_error(init_ddict(ddict, dict, dict_size, BY_REF, content_type)) {
        return ptr::null();
    }
    ddict.cast_const()
}

/// Frees a dynamically created dictionary. Static dictionaries remain owned
/// by their workspace provider.
#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeDDict(ddict: *mut ZSTD_DDict) -> usize {
    if !ddict.is_null() {
        let mem = (*ddict).c_mem;
        custom_free((*ddict).dict_buffer, mem);
        custom_free(ddict.cast::<c_void>(), mem);
    }
    0
}

#[no_mangle]
pub extern "C" fn ZSTD_estimateDDictSize(
    dict_size: usize,
    load_method: ZSTD_dictLoadMethod_e,
) -> usize {
    let base = size_of::<ZSTD_DDict>();
    if load_method == BY_REF {
        return base;
    }
    base.checked_add(dict_size).unwrap_or(error(MEMORY_ALLOCATION))
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_sizeof_DDict(ddict: *const ZSTD_DDict) -> usize {
    if ddict.is_null() {
        return 0;
    }
    let owned_size = if (*ddict).dict_buffer.is_null() {
        0
    } else {
        (*ddict).dict_size
    };
    size_of::<ZSTD_DDict>().wrapping_add(owned_size)
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_getDictID_fromDDict(ddict: *const ZSTD_DDict) -> c_uint {
    if ddict.is_null() {
        0
    } else {
        (*ddict).dict_id
    }
}
