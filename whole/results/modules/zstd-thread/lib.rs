#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case, non_upper_case_globals)]

#[cfg(not(all(target_os = "linux", target_arch = "x86_64", target_pointer_width = "64")))]
compile_error!("This port requires the Linux x86-64 LP64 pthread ABI.");

use std::ffi::{c_int, c_void};
use std::mem::size_of;
use std::ptr::{self, addr_of_mut, null, null_mut};

#[no_mangle]
pub static mut g_ZSTD_threading_useless_symbol: c_int = 0;

#[no_mangle]
pub static mut g_debuglevel: c_int = 0;

pub type ZSTD_allocFunction = Option<unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void>;
pub type ZSTD_freeFunction = Option<unsafe extern "C" fn(*mut c_void, *mut c_void)>;
pub type POOL_function = Option<unsafe extern "C" fn(*mut c_void)>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ZSTD_customMem {
    pub customAlloc: ZSTD_allocFunction,
    pub customFree: ZSTD_freeFunction,
    pub opaque: *mut c_void,
}

const DEFAULT_MEM: ZSTD_customMem = ZSTD_customMem {
    customAlloc: None,
    customFree: None,
    opaque: null_mut(),
};

type Pthread = usize;

#[repr(C)]
struct PthreadMutex {
    storage: [u64; 5],
}

#[repr(C)]
struct PthreadCond {
    storage: [u64; 6],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct POOL_job {
    function: POOL_function,
    opaque: *mut c_void,
}

#[repr(C)]
pub struct POOL_ctx {
    customMem: ZSTD_customMem,
    threads: *mut Pthread,
    threadCapacity: usize,
    threadLimit: usize,
    queue: *mut POOL_job,
    queueHead: usize,
    queueTail: usize,
    queueSize: usize,
    numThreadsBusy: usize,
    queueEmpty: c_int,
    queueMutex: PthreadMutex,
    queuePushCond: PthreadCond,
    queuePopCond: PthreadCond,
    shutdown: c_int,
}

pub type ZSTD_threadPool = POOL_ctx;

const _: [(); 240] = [(); size_of::<POOL_ctx>()];
const _: [(); 16] = [(); size_of::<POOL_job>()];

extern "C" {
    fn calloc(count: usize, size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

#[link(name = "pthread")]
extern "C" {
    fn pthread_create(
        thread: *mut Pthread,
        attr: *const c_void,
        start: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> c_int;
    fn pthread_join(thread: Pthread, result: *mut *mut c_void) -> c_int;

    fn pthread_mutex_init(mutex: *mut PthreadMutex, attr: *const c_void) -> c_int;
    fn pthread_mutex_destroy(mutex: *mut PthreadMutex) -> c_int;
    fn pthread_mutex_lock(mutex: *mut PthreadMutex) -> c_int;
    fn pthread_mutex_unlock(mutex: *mut PthreadMutex) -> c_int;

    fn pthread_cond_init(cond: *mut PthreadCond, attr: *const c_void) -> c_int;
    fn pthread_cond_destroy(cond: *mut PthreadCond) -> c_int;
    fn pthread_cond_wait(cond: *mut PthreadCond, mutex: *mut PthreadMutex) -> c_int;
    fn pthread_cond_signal(cond: *mut PthreadCond) -> c_int;
    fn pthread_cond_broadcast(cond: *mut PthreadCond) -> c_int;
}

unsafe fn custom_calloc(size: usize, mem: ZSTD_customMem) -> *mut c_void {
    match mem.customAlloc {
        Some(alloc) => {
            let allocation = alloc(mem.opaque, size);
            if !allocation.is_null() {
                allocation.cast::<u8>().write_bytes(0, size);
            }
            allocation
        }
        None => calloc(1, size),
    }
}

unsafe fn custom_free(allocation: *mut c_void, mem: ZSTD_customMem) {
    if !allocation.is_null() {
        match mem.customFree {
            Some(release) => release(mem.opaque, allocation),
            None => free(allocation),
        }
    }
}

unsafe extern "C" fn pool_thread(opaque: *mut c_void) -> *mut c_void {
    let ctx = opaque.cast::<POOL_ctx>();
    if ctx.is_null() {
        return null_mut();
    }

    let mutex = addr_of_mut!((*ctx).queueMutex);
    let push = addr_of_mut!((*ctx).queuePushCond);
    let pop = addr_of_mut!((*ctx).queuePopCond);

    loop {
        pthread_mutex_lock(mutex);
        while (*ctx).queueEmpty != 0 || (*ctx).numThreadsBusy >= (*ctx).threadLimit {
            if (*ctx).shutdown != 0 {
                pthread_mutex_unlock(mutex);
                return opaque;
            }
            pthread_cond_wait(pop, mutex);
        }

        let head = (*ctx).queueHead;
        let job = (*ctx).queue.add(head).read();
        (*ctx).queueHead = (head + 1) % (*ctx).queueSize;
        (*ctx).numThreadsBusy += 1;
        (*ctx).queueEmpty = ((*ctx).queueHead == (*ctx).queueTail) as c_int;
        pthread_cond_signal(push);
        pthread_mutex_unlock(mutex);

        (job.function.unwrap_unchecked())(job.opaque);

        pthread_mutex_lock(mutex);
        (*ctx).numThreadsBusy -= 1;
        pthread_cond_signal(push);
        pthread_mutex_unlock(mutex);
    }
}

#[no_mangle]
pub extern "C" fn ZSTD_createThreadPool(numThreads: usize) -> *mut ZSTD_threadPool {
    POOL_create(numThreads, 0)
}

#[no_mangle]
pub extern "C" fn POOL_create(numThreads: usize, queueSize: usize) -> *mut POOL_ctx {
    unsafe { POOL_create_advanced(numThreads, queueSize, DEFAULT_MEM) }
}

#[no_mangle]
pub unsafe extern "C" fn POOL_create_advanced(
    numThreads: usize,
    queueSize: usize,
    customMem: ZSTD_customMem,
) -> *mut POOL_ctx {
    if numThreads == 0 {
        return null_mut();
    }
    let Some(slots) = queueSize.checked_add(1) else {
        return null_mut();
    };
    let Some(queue_bytes) = slots.checked_mul(size_of::<POOL_job>()) else {
        return null_mut();
    };
    let Some(thread_bytes) = numThreads.checked_mul(size_of::<Pthread>()) else {
        return null_mut();
    };

    let ctx = custom_calloc(size_of::<POOL_ctx>(), customMem).cast::<POOL_ctx>();
    if ctx.is_null() {
        return null_mut();
    }

    (*ctx).queueSize = slots;
    (*ctx).queue = custom_calloc(queue_bytes, customMem).cast();
    (*ctx).queueEmpty = 1;

    let mutex = addr_of_mut!((*ctx).queueMutex);
    let push = addr_of_mut!((*ctx).queuePushCond);
    let pop = addr_of_mut!((*ctx).queuePopCond);
    let mutex_ok = pthread_mutex_init(mutex, null()) == 0;
    let push_ok = pthread_cond_init(push, null()) == 0;
    let pop_ok = pthread_cond_init(pop, null()) == 0;
    if !(mutex_ok && push_ok && pop_ok) {
        if mutex_ok {
            pthread_mutex_destroy(mutex);
        }
        if push_ok {
            pthread_cond_destroy(push);
        }
        if pop_ok {
            pthread_cond_destroy(pop);
        }
        custom_free((*ctx).queue.cast(), customMem);
        custom_free(ctx.cast(), customMem);
        return null_mut();
    }

    (*ctx).threads = custom_calloc(thread_bytes, customMem).cast();
    (*ctx).threadLimit = numThreads;
    (*ctx).customMem = customMem;
    if (*ctx).threads.is_null() || (*ctx).queue.is_null() {
        POOL_free(ctx);
        return null_mut();
    }

    if start_threads(ctx, numThreads) != 0 {
        POOL_free(ctx);
        return null_mut();
    }
    ctx
}

unsafe fn start_threads(ctx: *mut POOL_ctx, num_threads: usize) -> c_int {
    while (*ctx).threadCapacity < num_threads {
        let slot = (*ctx).threadCapacity;
        (*ctx).threadCapacity = slot + 1;
        if pthread_create((*ctx).threads.add(slot), null(), pool_thread, ctx.cast()) != 0 {
            (*ctx).threadCapacity = slot;
            return 1;
        }
    }
    0
}

unsafe fn pool_join(ctx: *mut POOL_ctx) {
    let mutex = addr_of_mut!((*ctx).queueMutex);
    pthread_mutex_lock(mutex);
    (*ctx).shutdown = 1;
    pthread_mutex_unlock(mutex);

    pthread_cond_broadcast(addr_of_mut!((*ctx).queuePushCond));
    pthread_cond_broadcast(addr_of_mut!((*ctx).queuePopCond));

    for i in 0..(*ctx).threadCapacity {
        pthread_join((*ctx).threads.add(i).read(), null_mut());
    }
}

#[no_mangle]
pub unsafe extern "C" fn POOL_free(ctx: *mut POOL_ctx) {
    if ctx.is_null() {
        return;
    }

    pool_join(ctx);
    pthread_mutex_destroy(addr_of_mut!((*ctx).queueMutex));
    pthread_cond_destroy(addr_of_mut!((*ctx).queuePushCond));
    pthread_cond_destroy(addr_of_mut!((*ctx).queuePopCond));

    let mem = (*ctx).customMem;
    custom_free((*ctx).queue.cast(), mem);
    custom_free((*ctx).threads.cast(), mem);
    custom_free(ctx.cast(), mem);
}

#[no_mangle]
pub unsafe extern "C" fn ZSTD_freeThreadPool(pool: *mut ZSTD_threadPool) {
    POOL_free(pool);
}

#[no_mangle]
pub unsafe extern "C" fn POOL_joinJobs(ctx: *mut POOL_ctx) {
    let mutex = addr_of_mut!((*ctx).queueMutex);
    let push = addr_of_mut!((*ctx).queuePushCond);
    pthread_mutex_lock(mutex);
    while (*ctx).queueEmpty == 0 || (*ctx).numThreadsBusy > 0 {
        pthread_cond_wait(push, mutex);
    }
    pthread_mutex_unlock(mutex);
}

#[no_mangle]
pub unsafe extern "C" fn POOL_sizeof(ctx: *const POOL_ctx) -> usize {
    if ctx.is_null() {
        return 0;
    }
    size_of::<POOL_ctx>()
        .wrapping_add((*ctx).queueSize.wrapping_mul(size_of::<POOL_job>()))
        .wrapping_add((*ctx).threadCapacity.wrapping_mul(size_of::<Pthread>()))
}

unsafe fn resize_locked(ctx: *mut POOL_ctx, num_threads: usize) -> c_int {
    let capacity = (*ctx).threadCapacity;
    if num_threads <= capacity {
        if num_threads == 0 {
            return 1;
        }
        (*ctx).threadLimit = num_threads;
        return 0;
    }

    (*ctx).threadLimit = num_threads;
    let Some(bytes) = num_threads.checked_mul(size_of::<Pthread>()) else {
        return 1;
    };
    let mem = (*ctx).customMem;
    let threads = custom_calloc(bytes, mem).cast::<Pthread>();
    if threads.is_null() {
        return 1;
    }
    ptr::copy_nonoverlapping((*ctx).threads, threads, capacity);
    custom_free((*ctx).threads.cast(), mem);
    (*ctx).threads = threads;
    start_threads(ctx, num_threads)
}

#[no_mangle]
pub unsafe extern "C" fn POOL_resize(ctx: *mut POOL_ctx, numThreads: usize) -> c_int {
    if ctx.is_null() {
        return 1;
    }
    let mutex = addr_of_mut!((*ctx).queueMutex);
    pthread_mutex_lock(mutex);
    let result = resize_locked(ctx, numThreads);
    pthread_cond_broadcast(addr_of_mut!((*ctx).queuePopCond));
    pthread_mutex_unlock(mutex);
    result
}

unsafe fn is_queue_full(ctx: *const POOL_ctx) -> bool {
    if (*ctx).queueSize > 1 {
        (*ctx).queueHead == ((*ctx).queueTail + 1) % (*ctx).queueSize
    } else {
        (*ctx).numThreadsBusy == (*ctx).threadLimit || (*ctx).queueEmpty == 0
    }
}

unsafe fn add_locked(ctx: *mut POOL_ctx, function: POOL_function, opaque: *mut c_void) {
    if (*ctx).shutdown != 0 {
        return;
    }
    let tail = (*ctx).queueTail;
    (*ctx).queueEmpty = 0;
    (*ctx).queue.add(tail).write(POOL_job { function, opaque });
    (*ctx).queueTail = (tail + 1) % (*ctx).queueSize;
    pthread_cond_signal(addr_of_mut!((*ctx).queuePopCond));
}

#[no_mangle]
pub unsafe extern "C" fn POOL_add(ctx: *mut POOL_ctx, function: POOL_function, opaque: *mut c_void) {
    let mutex = addr_of_mut!((*ctx).queueMutex);
    let push = addr_of_mut!((*ctx).queuePushCond);
    pthread_mutex_lock(mutex);
    while is_queue_full(ctx) && (*ctx).shutdown == 0 {
        pthread_cond_wait(push, mutex);
    }
    add_locked(ctx, function, opaque);
    pthread_mutex_unlock(mutex);
}

#[no_mangle]
pub unsafe extern "C" fn POOL_tryAdd(
    ctx: *mut POOL_ctx,
    function: POOL_function,
    opaque: *mut c_void,
) -> c_int {
    let mutex = addr_of_mut!((*ctx).queueMutex);
    pthread_mutex_lock(mutex);
    if is_queue_full(ctx) {
        pthread_mutex_unlock(mutex);
        return 0;
    }
    add_locked(ctx, function, opaque);
    pthread_mutex_unlock(mutex);
    1
}
