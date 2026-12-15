#![crate_type = "cdylib"]
#![allow(non_camel_case_types, non_snake_case)]

use std::ffi::{c_char, c_long, c_void};
use std::mem::{size_of, zeroed, MaybeUninit};
use std::ptr::{self, null_mut};
use std::slice;

type V = c_void;
type W = *mut drwav;
type A = *const drwav_allocation_callbacks;
type F = *const drwav_data_format;
type M = *mut drwav_metadata;
pub type drwav_container = i32;
pub type drwav_seek_origin = i32;
pub type drwav_result = i32;
pub type drwav_bool32 = u32;
pub type drwav_bool8 = u8;
pub type drwav_int8 = i8;
pub type drwav_uint8 = u8;
pub type drwav_int16 = i16;
pub type drwav_uint16 = u16;
pub type drwav_int32 = i32;
pub type drwav_uint32 = u32;
pub type drwav_int64 = i64;
pub type drwav_uint64 = u64;
pub type drwav_uintptr = u64;
pub type drwav_metadata_type = i32;
pub type drwav_metadata_location = i32;
pub type drwav_smpl_loop_type = i32;
pub type drwav_acid_flag = i32;

pub type drwav_read_proc = Option<unsafe extern "C" fn(*mut V, *mut V, usize) -> usize>;
pub type drwav_write_proc = Option<unsafe extern "C" fn(*mut V, *const V, usize) -> usize>;
pub type drwav_seek_proc = Option<unsafe extern "C" fn(*mut V, i32, drwav_seek_origin) -> u32>;
pub type drwav_tell_proc = Option<unsafe extern "C" fn(*mut V, *mut i64) -> u32>;
pub type drwav_chunk_proc = Option<unsafe extern "C" fn(
    *mut V, drwav_read_proc, drwav_seek_proc, *mut V, *const drwav_chunk_header,
    drwav_container, *const drwav_fmt,
) -> u64>;
type R = drwav_read_proc;
type O = drwav_write_proc;
type S = drwav_seek_proc;
type T = drwav_tell_proc;
type C = drwav_chunk_proc;

macro_rules! record {
    ($n:ident { $($f:ident:$t:ty),* $(,)? }) => {
        #[repr(C)] #[derive(Clone, Copy)]
        pub struct $n { $(pub $f:$t),* }
    };
}
record!(drwav_allocation_callbacks {
    pUserData:*mut V,
    onMalloc:Option<unsafe extern "C" fn(usize,*mut V)->*mut V>,
    onRealloc:Option<unsafe extern "C" fn(*mut V,usize,*mut V)->*mut V>,
    onFree:Option<unsafe extern "C" fn(*mut V,*mut V)>
});
#[repr(C)]
#[derive(Clone, Copy)]
pub union drwav_chunk_id { pub fourcc:[u8;4], pub guid:[u8;16] }
record!(drwav_chunk_header { id:drwav_chunk_id,sizeInBytes:u64,paddingSize:u32 });
record!(drwav_fmt {
    formatTag:u16,channels:u16,sampleRate:u32,avgBytesPerSec:u32,blockAlign:u16,
    bitsPerSample:u16,extendedSize:u16,validBitsPerSample:u16,channelMask:u32,subFormat:[u8;16]
});
record!(drwav__memory_stream { data:*const u8,dataSize:usize,currentReadPos:usize });
record!(drwav__memory_stream_write {
    ppData:*mut *mut V,pDataSize:*mut usize,dataSize:usize,dataCapacity:usize,currentWritePos:usize
});
record!(drwav_data_format { container:i32,format:u32,channels:u32,sampleRate:u32,bitsPerSample:u32 });
record!(drwav_smpl_loop {
    cuePointId:u32,r#type:u32,firstSampleOffset:u32,lastSampleOffset:u32,sampleFraction:u32,playCount:u32
});
record!(drwav_smpl {
    manufacturerId:u32,productId:u32,samplePeriodNanoseconds:u32,midiUnityNote:u32,
    midiPitchFraction:u32,smpteFormat:u32,smpteOffset:u32,sampleLoopCount:u32,
    samplerSpecificDataSizeInBytes:u32,pLoops:*mut drwav_smpl_loop,pSamplerSpecificData:*mut u8
});
record!(drwav_inst {
    midiUnityNote:i8,fineTuneCents:i8,gainDecibels:i8,lowNote:i8,highNote:i8,lowVelocity:i8,highVelocity:i8
});
record!(drwav_cue_point {
    id:u32,playOrderPosition:u32,dataChunkId:[u8;4],chunkStart:u32,blockStart:u32,sampleOffset:u32
});
record!(drwav_cue { cuePointCount:u32,pCuePoints:*mut drwav_cue_point });
record!(drwav_acid {
    flags:u32,midiUnityNote:u16,reserved1:u16,reserved2:f32,numBeats:u32,
    meterDenominator:u16,meterNumerator:u16,tempo:f32
});
record!(drwav_list_label_or_note { cuePointId:u32,stringLength:u32,pString:*mut c_char });
record!(drwav_bext {
    pDescription:*mut c_char,pOriginatorName:*mut c_char,pOriginatorReference:*mut c_char,
    pOriginationDate:[c_char;10],pOriginationTime:[c_char;8],timeReference:u64,version:u16,
    pCodingHistory:*mut c_char,codingHistorySize:u32,pUMID:*mut u8,loudnessValue:u16,
    loudnessRange:u16,maxTruePeakLevel:u16,maxMomentaryLoudness:u16,maxShortTermLoudness:u16
});
record!(drwav_list_info_text { stringLength:u32,pString:*mut c_char });
record!(drwav_list_labelled_cue_region {
    cuePointId:u32,sampleLength:u32,purposeId:[u8;4],country:u16,language:u16,dialect:u16,
    codePage:u16,stringLength:u32,pString:*mut c_char
});
record!(drwav_unknown_metadata { id:[u8;4],chunkLocation:i32,dataSizeInBytes:u32,pData:*mut u8 });
#[repr(C)]
#[derive(Clone, Copy)]
pub union drwav_metadata_data {
    pub cue:drwav_cue, pub smpl:drwav_smpl, pub acid:drwav_acid, pub inst:drwav_inst,
    pub bext:drwav_bext, pub labelOrNote:drwav_list_label_or_note,
    pub labelledCueRegion:drwav_list_labelled_cue_region, pub infoText:drwav_list_info_text,
    pub unknown:drwav_unknown_metadata,
}
record!(drwav_metadata { r#type:i32,data:drwav_metadata_data });
record!(drwav_msadpcm {
    bytesRemainingInBlock:u32,predictor:[u16;2],delta:[i32;2],cachedFrames:[i32;4],
    cachedFrameCount:u32,prevFrames:[[i32;2];2]
});
record!(drwav_ima {
    bytesRemainingInBlock:u32,predictor:[i32;2],stepIndex:[i32;2],cachedFrames:[i32;16],cachedFrameCount:u32
});
record!(drwav_aiff { isLE:u8,isUnsigned:u8 });
record!(drwav {
    onRead:R,onWrite:O,onSeek:S,onTell:T,pUserData:*mut V,allocationCallbacks:drwav_allocation_callbacks,
    container:i32,fmt:drwav_fmt,sampleRate:u32,channels:u16,bitsPerSample:u16,translatedFormatTag:u16,
    totalPCMFrameCount:u64,dataChunkDataSize:u64,dataChunkDataPos:u64,bytesRemaining:u64,
    readCursorInPCMFrames:u64,dataChunkDataSizeTargetWrite:u64,isSequentialWrite:u32,
    pMetadata:M,metadataCount:u32,memoryStream:drwav__memory_stream,
    memoryStreamWrite:drwav__memory_stream_write,msadpcm:drwav_msadpcm,ima:drwav_ima,aiff:drwav_aiff
});

const RIFF:i32=0;
const RIFX:i32=1;
const W64:i32=2;
const RF64:i32=3;
const AIFF:i32=4;
const RG:[u8;12]=[0x2e,0x91,0xcf,0x11,0xa5,0xd6,0x28,0xdb,4,0xc1,0,0];
const WG:[u8;12]=[0xf3,0xac,0xd3,0x11,0x8c,0xd1,0,0xc0,0x4f,0x8e,0xdb,0x8a];
const INFO:[[u8;4];14]=[*b"ISFT",*b"ICOP",*b"INAM",*b"IART",*b"ICMT",*b"ICRD",*b"IGNR",
    *b"IPRD",*b"ITRK",*b"IARL",*b"ICMS",*b"IKEY",*b"IMED",*b"ISBJ"];

extern "C" {
    fn malloc(n:usize)->*mut V;
    fn realloc(p:*mut V,n:usize)->*mut V;
    fn free(p:*mut V);
    fn fopen(path:*const c_char,mode:*const c_char)->*mut V;
    fn fclose(f:*mut V)->i32;
    fn fread(p:*mut V,size:usize,n:usize,f:*mut V)->usize;
    fn fwrite(p:*const V,size:usize,n:usize,f:*mut V)->usize;
    fn fseek(f:*mut V,o:c_long,k:i32)->i32;
    fn ftell(f:*mut V)->c_long;
    fn wcsrtombs(dst:*mut c_char,src:*mut *const i32,n:usize,state:*mut V)->usize;
}
unsafe extern "C" fn default_malloc(n:usize,_:*mut V)->*mut V { malloc(n) }
unsafe extern "C" fn default_realloc(p:*mut V,n:usize,_:*mut V)->*mut V { realloc(p,n) }
unsafe extern "C" fn default_free(p:*mut V,_:*mut V) { free(p) }

unsafe fn callbacks(a:A)->drwav_allocation_callbacks {
    a.as_ref().copied().unwrap_or(drwav_allocation_callbacks {
        pUserData:null_mut(),onMalloc:Some(default_malloc),onRealloc:Some(default_realloc),onFree:Some(default_free)
    })
}
impl drwav_allocation_callbacks {
    fn valid(self)->bool { self.onFree.is_some() && (self.onMalloc.is_some() || self.onRealloc.is_some()) }
    unsafe fn alloc(self,n:usize)->*mut V {
        if let Some(f)=self.onMalloc { f(n,self.pUserData) }
        else if let Some(f)=self.onRealloc { f(null_mut(),n,self.pUserData) }
        else { null_mut() }
    }
    unsafe fn release(self,p:*mut V) {
        if !p.is_null() { if let Some(f)=self.onFree { f(p,self.pUserData); } }
    }
    unsafe fn grow(self,p:*mut V,n:usize,old:usize)->*mut V {
        if let Some(f)=self.onRealloc { return f(p,n,self.pUserData); }
        let q=self.alloc(n);
        if !p.is_null() && !q.is_null() {
            ptr::copy_nonoverlapping(p.cast::<u8>(),q.cast(),old);
            self.release(p);
        }
        q
    }
}
macro_rules! export {
    ($n:ident($($p:ident:$t:ty),*) $(-> $r:ty)? $body:block) => {
        #[no_mangle] pub unsafe extern "C" fn $n($($p:$t),*) $(-> $r)? $body
    };
}

export!(drwav_free(p:*mut V,a:A) { callbacks(a).release(p); });
unsafe fn put<T>(p:*mut T,x:T) { if !p.is_null() { p.write(x); } }
export!(drwav_version(a:*mut u32,b:*mut u32,c:*mut u32) { put(a,0);put(b,14);put(c,7); });
#[no_mangle]
pub extern "C" fn drwav_version_string()->*const c_char { c"0.14.7".as_ptr() }

macro_rules! bytes {
    ($($n:ident:$t:ty),*) => { $(export!($n(p:*const u8)->$t {
        <$t>::from_le_bytes(p.cast::<[u8;size_of::<$t>()]>().read_unaligned())
    });)* };
}
bytes!(drwav_bytes_to_u16:u16,drwav_bytes_to_s16:i16,drwav_bytes_to_u32:u32,
    drwav_bytes_to_s32:i32,drwav_bytes_to_u64:u64,drwav_bytes_to_s64:i64,drwav_bytes_to_f32:f32);
export!(drwav_guid_equal(a:*const u8,b:*const u8)->u32 {
    (a.cast::<[u8;16]>().read() == b.cast::<[u8;16]>().read()) as u32
});
export!(drwav_fourcc_equal(a:*const u8,b:*const c_char)->u32 {
    for i in 0..4 {
        if *a.add(i) as i32 != *b.add(i) as i32 {return 0}
    }
    1
});
export!(drwav_fmt_get_format(f:*const drwav_fmt)->u16 {
    match f.as_ref() { None=>0,Some(f) if f.formatTag==0xfffe=>u16::from_le_bytes([f.subFormat[0],f.subFormat[1]]),
        Some(f)=>f.formatTag }
});
fn alaw(x:u8)->i16 {
    let x=x^0x55;
    let e=(x>>4)&7;
    let m=((x&15) as i32)<<4;
    let v=if e==0 {m+8} else {(m+264)<<(e-1)};
    (if x&128!=0 {v} else {-v}) as i16
}
fn mulaw(x:u8)->i16 {
    let x=!x;
    let v=((((x&15) as i32)*8+132)<<((x>>4)&7))-132;
    (if x&128!=0 {-v} else {v}) as i16
}
fn u8s(x:u8)->i32 { (x as i32-128)<<24 }
unsafe fn s24(p:*const u8)->i32 { i32::from_le_bytes([0,*p,*p.add(1),*p.add(2)]) }
fn f16(x:f64)->i16 { (x*32768.0) as i16 }
fn f32i(x:f64)->i32 { (x*2147483648.0) as i32 }
fn n16(x:i16)->f32 { x as f32/32768.0 }
fn n32(x:i32)->f32 { (x as f64/2147483648.0) as f32 }

macro_rules! conv {
    ($n:ident,$o:ty,$i:ty,$s:expr,$f:expr) => {
        export!($n(o:*mut $o,p:*const $i,n:usize) {
            if o.is_null() || p.is_null() { return; }
            for j in 0..n { o.add(j).write_unaligned(($f)(p.add(j*$s))); }
        });
    };
}
conv!(drwav_u8_to_s16,i16,u8,1,|p:*const u8| (u8s(*p)>>16) as i16);
conv!(drwav_u8_to_s32,i32,u8,1,|p:*const u8| u8s(*p));
conv!(drwav_u8_to_f32,f32,u8,1,|p:*const u8| n32(u8s(*p)));
conv!(drwav_s16_to_s32,i32,i16,1,|p:*const i16| (p.read_unaligned() as i32)<<16);
conv!(drwav_s16_to_f32,f32,i16,1,|p:*const i16| n16(p.read_unaligned()));
conv!(drwav_s24_to_s16,i16,u8,3,|p| (s24(p)>>16) as i16);
conv!(drwav_s24_to_s32,i32,u8,3,|p| s24(p));
conv!(drwav_s24_to_f32,f32,u8,3,|p| n32(s24(p)));
conv!(drwav_s32_to_s16,i16,i32,1,|p:*const i32| (p.read_unaligned()>>16) as i16);
conv!(drwav_s32_to_f32,f32,i32,1,|p:*const i32| n32(p.read_unaligned()));
conv!(drwav_f32_to_s16,i16,f32,1,|p:*const f32| f16(p.read_unaligned() as f64));
conv!(drwav_f32_to_s32,i32,f32,1,|p:*const f32| f32i(p.read_unaligned() as f64));
conv!(drwav_f64_to_s16,i16,f64,1,|p:*const f64| f16(p.read_unaligned()));
conv!(drwav_f64_to_s32,i32,f64,1,|p:*const f64| f32i(p.read_unaligned()));
conv!(drwav_f64_to_f32,f32,f64,1,|p:*const f64| p.read_unaligned() as f32);
macro_rules! law {
    ($a:ident,$b:ident,$c:ident,$f:ident) => {
        conv!($a,i16,u8,1,|p:*const u8| $f(*p));
        conv!($b,i32,u8,1,|p:*const u8| ($f(*p) as i32)<<16);
        conv!($c,f32,u8,1,|p:*const u8| n16($f(*p)));
    };
}
law!(drwav_alaw_to_s16,drwav_alaw_to_s32,drwav_alaw_to_f32,alaw);
law!(drwav_mulaw_to_s16,drwav_mulaw_to_s32,drwav_mulaw_to_f32,mulaw);

fn u16at(b:&[u8],i:usize,be:bool)->u16 {
    let x=u16::from_le_bytes(b[i..i+2].try_into().unwrap());
    if be {x.swap_bytes()} else {x}
}
fn u32at(b:&[u8],i:usize,be:bool)->u32 {
    let x=u32::from_le_bytes(b[i..i+4].try_into().unwrap());
    if be {x.swap_bytes()} else {x}
}
fn u64at(b:&[u8],i:usize)->u64 { u64::from_le_bytes(b[i..i+8].try_into().unwrap()) }
fn l16(b:&[u8],i:usize)->u16 { u16at(b,i,false) }
fn l32(b:&[u8],i:usize)->u32 { u32at(b,i,false) }
fn compressed(t:u16)->bool { t==2 || t==17 }
fn padding(c:i32,n:u64)->u64 { n%if c==W64 {8} else {2} }

unsafe fn bpf(w:W)->usize {
    let b=(*w).bitsPerSample as usize;
    let c=(*w).fmt.channels as usize;
    let n=if b%8==0 { b*c/8 } else { (*w).fmt.blockAlign as usize };
    if matches!((*w).translatedFormatTag,6|7) && n!=c {0} else {n}
}
unsafe fn read(w:W,b:&mut [u8])->usize {
    (*w).onRead.map_or(0,|f| f((*w).pUserData,b.as_mut_ptr().cast(),b.len()).min(b.len()))
}
unsafe fn seek(w:W,n:i32,k:i32)->bool {
    (*w).onSeek.is_some_and(|f| f((*w).pUserData,n,k)!=0)
}
unsafe fn advance(w:W,mut n:u64)->bool {
    while n!=0 {
        let x=n.min(i32::MAX as u64);
        if !seek(w,x as i32,1) {return false}
        n-=x;
    }
    true
}
unsafe fn start(w:W,n:u64)->bool {
    let x=n.min(i32::MAX as u64);
    seek(w,x as i32,0) && advance(w,n-x)
}
struct Input { w:W,pos:u64 }
impl Input {
    unsafe fn fetch(&mut self,b:&mut [u8])->Option<()> {
        let n=read(self.w,b);
        self.pos=self.pos.checked_add(n as u64)?;
        (n==b.len()).then_some(())
    }
    unsafe fn get<const N:usize>(&mut self)->Option<[u8;N]> {
        let mut b=[0;N]; self.fetch(&mut b)?; Some(b)
    }
    unsafe fn skip(&mut self,n:u64)->Option<()> {
        let p=self.pos.checked_add(n)?;
        if !advance(self.w,n) {return None}
        self.pos=p; Some(())
    }
    unsafe fn reset(&mut self,p:u64)->Option<()> {
        if !start(self.w,p) {return None}
        self.pos=p; Some(())
    }
    unsafe fn header(&mut self,c:i32)->Option<drwav_chunk_header> {
        let mut id=[0;16];
        let n=if c==W64 {16} else {4};
        self.fetch(&mut id[..n])?;
        let size=if c==W64 {u64::from_le_bytes(self.get()?).checked_sub(24)?}
            else {u32at(&self.get::<4>()?,0,matches!(c,RIFX|AIFF)) as u64};
        Some(drwav_chunk_header {id:drwav_chunk_id {guid:id},sizeInBytes:size,paddingSize:padding(c,size) as u32})
    }
    unsafe fn fmt(&mut self,n:u64,be:bool)->Option<drwav_fmt> {
        if n<16 {return None}
        let b=self.get::<16>()?;
        let mut f=drwav_fmt {
            formatTag:u16at(&b,0,be),channels:u16at(&b,2,be),sampleRate:u32at(&b,4,be),
            avgBytesPerSec:u32at(&b,8,be),blockAlign:u16at(&b,12,be),bitsPerSample:u16at(&b,14,be),
            ..zeroed()
        };
        if n>16 {
            if n<18 {return None}
            f.extendedSize=u16at(&self.get::<2>()?,0,be);
            let left=n.checked_sub(18+f.extendedSize as u64)?;
            if f.formatTag==0xfffe && f.extendedSize!=0 {
                if f.extendedSize!=22 {return None}
                let b=self.get::<22>()?;
                f.validBitsPerSample=u16at(&b,0,be);
                f.channelMask=u32at(&b,2,be);
                f.subFormat.copy_from_slice(&b[6..]);
            } else {self.skip(f.extendedSize as u64)?;}
            if left>i32::MAX as u64 || !seek(self.w,left as i32,1) {return None}
            self.pos+=left;
        }
        Some(f)
    }
    unsafe fn payload(&mut self,n:u64)->Option<Vec<u8>> {
        let n=usize::try_from(n).ok()?;
        let mut data=Vec::new();
        let mut buf=[0;8192];
        while data.len()<n {
            let k=(n-data.len()).min(buf.len());
            self.fetch(&mut buf[..k])?;
            data.try_reserve(k).ok()?;
            data.extend_from_slice(&buf[..k]);
        }
        Some(data)
    }
}

struct Meta { id:[u8;4], loc:i32, kind:i32, b:Vec<u8> }
fn meta_kind(id:[u8;4],loc:i32,b:&[u8])->Option<i32> {
    let n=b.len();
    Some(if loc==1 {
        match &id {
            b"smpl" => {
                if n<36 || 36+24*l32(b,28) as u64+l32(b,32) as u64>n as u64 {return None}
                2
            }
            b"inst" => {if n!=7 {return None} 4}
            b"cue " => {if n<4 || l32(b,0) as usize!=(n-4)/24 {return None} 8}
            b"acid" => {if n!=24 {return None} 16}
            b"bext" => {if n<602 {return None} 32}
            b"data"|b"fmt "|b"fact" => return None,
            _=>1
        }
    } else {
        match &id {
            b"labl"|b"note" => {if n<4 {return None} if &id==b"labl" {64} else {128}}
            b"ltxt" => {if n<20 {return None} 256}
            b"data"|b"fmt "|b"fact" => return None,
            _=>INFO.iter().position(|x| *x==id).map_or(1,|i|1<<(9+i))
        }
    })
}
fn add_meta(out:&mut Vec<Meta>,id:[u8;4],loc:i32,b:Vec<u8>) {
    if let Some(kind)=meta_kind(id,loc,&b) {
        if loc!=0 || kind!=1 {out.push(Meta{id,loc,kind,b});}
    }
}
fn collect_meta(out:&mut Vec<Meta>,id:[u8;4],b:Vec<u8>) {
    if &id!=b"LIST" && &id!=b"list" {add_meta(out,id,1,b);return}
    let mut p=0;
    let mut loc=0;
    while b.len()-p>=4 {
        let id:[u8;4]=b[p..p+4].try_into().unwrap();
        p+=4;
        if &id==b"INFO" {loc=2;continue}
        if &id==b"adtl" {loc=3;continue}
        if b.len()-p<4 {break}
        let n=l32(&b,p) as usize;
        p+=4;
        if n as u64+(n%2) as u64>(b.len()-p) as u64 {break}
        add_meta(out,id,loc,b[p..p+n].to_vec());
        p+=n+n%2;
    }
}
struct Arena(*mut u8);
impl Arena {
    unsafe fn copy(&mut self,b:&[u8],align:usize,nul:bool)->*mut u8 {
        self.0=self.0.add((align-self.0 as usize%align)%align);
        let p=self.0;
        ptr::copy_nonoverlapping(b.as_ptr(),p,b.len());
        self.0=p.add(b.len());
        if nul {self.0.write(0);self.0=self.0.add(1);}
        p
    }
    unsafe fn text(&mut self,b:&[u8])->(*mut c_char,u32) {
        if b.is_empty() {return (null_mut(),0)}
        (self.copy(b,1,true).cast(),(b.len()-usize::from(b.last()==Some(&0))) as u32)
    }
    unsafe fn fixed(&mut self,b:&[u8])->*mut c_char {
        let n=b.iter().position(|&x|x==0).unwrap_or(b.len());
        self.text(&b[..n]).0
    }
}
impl Meta {
    fn extra(&self)->usize {
        let b=&self.b;
        match self.kind {
            2=>24*l32(b,28) as usize+l32(b,32) as usize+7,
            4|16=>0,
            8=>(b.len()-4)/24*24+7,
            32=>64+[&b[..256],&b[256..288],&b[288..320]].iter()
                .map(|s|s.iter().position(|&x|x==0).unwrap_or(s.len())+1).sum::<usize>()+b.len()-602+1,
            1=>b.len(),
            64|128=>b.len()-4+1,
            256=>b.len()-20+1,
            _=>b.len()+1,
        }
    }
}
unsafe fn materialize(w:W,meta:&[Meta])->Option<()> {
    if meta.is_empty() {return Some(())}
    let headers=meta.len().checked_mul(size_of::<drwav_metadata>())?;
    let size=meta.iter().try_fold(headers,|n,m|n.checked_add(m.extra()))?;
    if size>isize::MAX as usize || meta.len()>u32::MAX as usize {return None}
    let a=(*w).allocationCallbacks;
    if let Some(f)=a.onFree {f(null_mut(),a.pUserData);}
    let p=a.alloc(size).cast::<drwav_metadata>();
    if p.is_null() {return None}
    ptr::write_bytes(p,0,meta.len());
    let mut arena=Arena(p.cast::<u8>().add(headers));
    for (i,m) in meta.iter().enumerate() {
        let q=p.add(i);
        (*q).r#type=m.kind;
        let b=m.b.as_slice();
        let d=&mut (*q).data;
        match m.kind {
            1=>d.unknown=drwav_unknown_metadata {id:m.id,chunkLocation:m.loc,
                dataSizeInBytes:b.len() as u32,pData:arena.copy(b,1,false)},
            2=>{
                let loops=l32(b,28);
                let bytes=l32(b,32);
                let end=36+24*loops as usize;
                d.smpl=drwav_smpl {
                    manufacturerId:l32(b,0),productId:l32(b,4),samplePeriodNanoseconds:l32(b,8),
                    midiUnityNote:l32(b,12),midiPitchFraction:l32(b,16),smpteFormat:l32(b,20),
                    smpteOffset:l32(b,24),sampleLoopCount:loops,samplerSpecificDataSizeInBytes:bytes,
                    pLoops:arena.copy(&b[36..end],8,false).cast(),
                    pSamplerSpecificData:if bytes==0 {null_mut()} else {arena.copy(&b[end..end+bytes as usize],1,false)}
                };
            }
            4=>d.inst=b.as_ptr().cast::<drwav_inst>().read_unaligned(),
            8=>{
                let n=l32(b,0);
                d.cue=drwav_cue {cuePointCount:n,pCuePoints:arena.copy(&b[4..4+24*n as usize],8,false).cast()};
            }
            16=>d.acid=b.as_ptr().cast::<drwav_acid>().read_unaligned(),
            32=>d.bext=drwav_bext {
                pDescription:arena.fixed(&b[..256]),pOriginatorName:arena.fixed(&b[256..288]),
                pOriginatorReference:arena.fixed(&b[288..320]),
                pOriginationDate:std::array::from_fn(|i|b[320+i] as c_char),
                pOriginationTime:std::array::from_fn(|i|b[330+i] as c_char),
                timeReference:u64at(b,338),version:l16(b,346),pUMID:arena.copy(&b[348..412],1,false),
                loudnessValue:l16(b,412),loudnessRange:l16(b,414),maxTruePeakLevel:l16(b,416),
                maxMomentaryLoudness:l16(b,418),maxShortTermLoudness:l16(b,420),
                codingHistorySize:(b.len()-602) as u32,
                pCodingHistory:if b.len()==602 {null_mut()} else {arena.copy(&b[602..],1,true).cast()},
            },
            64|128=>{
                let (pString,stringLength)=arena.text(&b[4..]);
                d.labelOrNote=drwav_list_label_or_note {cuePointId:l32(b,0),pString,stringLength};
            }
            256=>{
                let (pString,stringLength)=arena.text(&b[20..]);
                d.labelledCueRegion=drwav_list_labelled_cue_region {
                    cuePointId:l32(b,0),sampleLength:l32(b,4),purposeId:b[8..12].try_into().unwrap(),
                    country:l16(b,12),language:l16(b,14),dialect:l16(b,16),codePage:l16(b,18),pString,stringLength
                };
            }
            _=>{
                let (pString,stringLength)=arena.text(b);
                d.infoText=drwav_list_info_text {pString,stringLength};
            }
        }
    }
    (*w).pMetadata=p;
    (*w).metadataCount=meta.len() as u32;
    Some(())
}
export!(drwav_take_ownership_of_metadata(w:W)->M {
    if w.is_null() {return null_mut()}
    (*w).metadataCount=0;
    ptr::replace(ptr::addr_of_mut!((*w).pMetadata),null_mut())
});

fn aiff_rate(b:&[u8])->Option<u32> {
    let e=u16at(b,0,true);
    let m=u64::from_be_bytes(b[2..10].try_into().unwrap());
    if e==0 && m==0 {return Some(0)}
    let x=(e&0x7fff) as i32-16383;
    if x>=63 || (e&0x7fff)==0x7fff {return None}
    if x<1 {return Some(0)}
    if e&0x8000!=0 {return None}
    u32::try_from(m>>(63-x)).ok()
}
unsafe fn init_reader(w:W,chunk:C,cu:*mut V,flags:u32)->Option<()> {
    let seq=flags&1!=0;
    let mut file_size=None;
    if !seq {
        if let Some(t)=(*w).onTell {
            let mut n=0;
            if seek(w,0,2) && t((*w).pUserData,&mut n)!=0 && n>=0 {file_size=Some(n as u64);}
            if !seek(w,0,0) {return None}
        }
    }
    let mut i=Input{w,pos:0};
    let c=match &i.get::<4>()? {
        b"RIFF"=>RIFF,b"RIFX"=>RIFX,b"RF64"=>RF64,b"FORM"=>AIFF,
        b"riff"=>{if i.get::<12>()?!=RG {return None} W64}
        _=>return None,
    };
    (*w).container=c;
    let be=matches!(c,RIFX|AIFF);
    let mut aifc=false;
    if c==W64 {
        if u64::from_le_bytes(i.get()?)<80 {return None}
        let b=i.get::<16>()?;
        if &b[..4]!=b"wave" || b[4..]!=WG {return None}
    } else {
        let n=u32at(&i.get::<4>()?,0,be);
        let form=i.get::<4>()?;
        if c==AIFF {
            if n<18 || (&form!=b"AIFF" && &form!=b"AIFC") {return None}
            aifc=&form==b"AIFC";
        } else if &form!=b"WAVE" || (c==RF64 && n!=u32::MAX) {return None}
    }
    let mut fact=0;
    let mut data_size=0;
    if c==RF64 {
        let h=i.header(c)?;
        if h.id.fourcc!=*b"ds64" || h.sizeInBytes<24 {return None}
        i.skip(8)?;
        data_size=u64::from_le_bytes(i.get()?);
        fact=u64::from_le_bytes(i.get()?);
        i.skip(h.sizeInBytes-24+h.paddingSize as u64)?;
    }
    let metadata=!seq && flags&2!=0 && matches!(c,RIFF|RF64);
    let mut meta=Vec::new();
    let mut fmt:drwav_fmt=zeroed();
    let mut have_fmt=false;
    let mut data_pos=None;
    let mut unknown=false;
    let mut aiff_frames=0;
    while let Some(h)=i.header(c) {
        let pos=i.pos;
        let n=h.sizeInBytes;
        let padded=n.checked_add(h.paddingSize as u64)?;
        let id=h.id.fourcc;
        if !seq {
            if let Some(f)=chunk {
                if f(cu,(*w).onRead,(*w).onSeek,(*w).pUserData,&h,c,&fmt)>0 {i.reset(pos)?;}
            }
        }
        let wave=c!=AIFF && (c!=W64 || h.id.guid[4..]==WG);
        let mut left=padded;
        if wave && &id==b"fmt " {
            fmt=i.fmt(n,be)?;
            have_fmt=true;
            left=h.paddingSize as u64;
        } else if wave && &id==b"data" {
            data_pos=Some(pos);
            if c!=RF64 {data_size=n;}
            unknown=matches!(c,RIFF|RIFX) && data_size==u32::MAX as u64;
            if !metadata || unknown {break}
        } else if wave && &id==b"fact" {
            if c==W64 {
                if n<8 {return None}
                fact=u64::from_le_bytes(i.get()?);left-=8;
            } else if c!=RF64 {
                if n<4 {return None}
                fact=u32at(&i.get::<4>()?,0,be) as u64;left-=4;
            }
        } else if c==AIFF && &id==b"COMM" {
            if (!aifc && n!=18) || (aifc && n<24) {return None}
            let mut b=[0;24];
            let count=if aifc {24} else {18};
            i.fetch(&mut b[..count])?;
            let ch=u16at(&b,0,true);
            aiff_frames=u32at(&b,2,true) as u64;
            let bits=u16at(&b,6,true);
            let rate=aiff_rate(&b[8..18])?;
            let t=if !aifc {1} else {
                match &b[18..22] {
                    b"NONE"=>1,
                    b"raw "=>{(*w).aiff.isUnsigned=(bits==8) as u8;1}
                    b"sowt"=>{(*w).aiff.isLE=1;1}
                    b"fl32"|b"FL32"|b"fl64"|b"FL64"=>3,
                    b"alaw"|b"ALAW"=>6,b"ulaw"|b"ULAW"=>7,
                    _=>return None,
                }
            };
            let rounded=bits.wrapping_add(7)&!7;
            let align=(ch as u32*rounded as u32/8) as u16;
            fmt=drwav_fmt {formatTag:t,channels:ch,sampleRate:rate,
                avgBytesPerSec:(align as u32).wrapping_mul(rate),
                blockAlign:if matches!(t,6|7) && rounded>8 {ch} else {align},
                bitsPerSample:if matches!(t,6|7) && rounded>8 {8} else {rounded},..zeroed()};
            have_fmt=true;
            left=n-count as u64;
        } else if c==AIFF && &id==b"SSND" {
            if n<8 {return None}
            let b=i.get::<8>()?;
            let off=u32at(&b,0,true) as u64;
            data_pos=Some(i.pos.checked_add(off)?);
            data_size=n.saturating_sub(off);
            if seq {
                if !have_fmt {return None}
                i.skip(off)?;
                break
            }
            left-=8;
        } else if metadata {
            if n>file_size.unwrap_or(u64::MAX) {return None}
            if let Some(b)=i.payload(n) {collect_meta(&mut meta,id,b);}
            else {break}
            left=h.paddingSize as u64;
        }
        if i.skip(left).is_none() {break}
    }
    let pos=data_pos?;
    (*w).dataChunkDataPos=pos;
    if !have_fmt || fmt.channels==0 || fmt.channels>256 || fmt.sampleRate==0 ||
        fmt.sampleRate>384000 || fmt.bitsPerSample==0 || fmt.bitsPerSample>64 || fmt.blockAlign==0 {
        return None
    }
    let t=if fmt.formatTag==0xfffe {u16at(&fmt.subFormat,0,be)} else {fmt.formatTag};
    if matches!(c,RIFF|RIFX|RF64) && !compressed(t) {fact=0;}
    if let Some(n)=file_size {
        data_size=data_size.min(n.checked_sub(pos)?);
        if unknown {data_size=n-pos;}
    } else if unknown && !seq {
        data_size=0;
        let mut b=[0;4096];
        loop {
            let n=read(w,&mut b);
            data_size=data_size.checked_add(n as u64)?;
            if n<b.len() {break}
        }
    }
    if !seq {i.reset(pos)?;}
    (*w).fmt=fmt;
    (*w).sampleRate=fmt.sampleRate;
    (*w).channels=fmt.channels;
    (*w).bitsPerSample=fmt.bitsPerSample;
    (*w).translatedFormatTag=t;
    let frame=bpf(w) as u64;
    if frame==0 || (compressed(t) && fmt.channels>2) {return None}
    if !compressed(t) {data_size-=data_size%frame;}
    (*w).bytesRemaining=data_size;
    (*w).dataChunkDataSize=data_size;
    (*w).totalPCMFrameCount=if fact!=0 {fact} else if aiff_frames!=0 {aiff_frames}
        else if compressed(t) {
            let blocks=data_size.div_ceil(fmt.blockAlign as u64);
            let ch=fmt.channels as u64;
            let h=blocks.checked_mul(ch*if t==2 {6} else {4})?;
            if h>=data_size {return None}
            ((data_size-h) as u128*2/ch as u128+if t==17 {blocks as u128} else {0}) as u64
        } else {data_size/frame};
    materialize(w,&meta)
}
unsafe fn pre_read(w:W,r:R,s:S,t:T,u:*mut V,a:A)->bool {
    if w.is_null() || r.is_none() || s.is_none() {return false}
    let a=callbacks(a);
    w.write(zeroed());
    (*w).onRead=r;(*w).onSeek=s;(*w).onTell=t;(*w).pUserData=u;(*w).allocationCallbacks=a;
    a.valid()
}
export!(drwav_init_ex(w:W,r:R,s:S,t:T,c:C,u:*mut V,v:*mut V,f:u32,a:A)->u32 {
    (pre_read(w,r,s,t,u,a) && init_reader(w,c,v,f).is_some()) as u32
});
export!(drwav_init(w:W,r:R,s:S,t:T,u:*mut V,a:A)->u32 {
    drwav_init_ex(w,r,s,t,None,u,null_mut(),0,a)
});
export!(drwav_init_with_metadata(w:W,r:R,s:S,t:T,u:*mut V,f:u32,a:A)->u32 {
    drwav_init_ex(w,r,s,t,None,u,null_mut(),f|2,a)
});
fn mempos(cur:usize,end:usize,n:i32,k:i32)->Option<usize> {
    let base=match k {0=>0,1=>cur,2=>end,_=>return None};
    let p=base.checked_add_signed(n as isize)?;
    (p<=end).then_some(p)
}
unsafe extern "C" fn mem_read(u:*mut V,p:*mut V,n:usize)->usize {
    let m=&mut (*u.cast::<drwav>()).memoryStream;
    let n=n.min(m.dataSize-m.currentReadPos);
    if n!=0 {
        if !p.is_null() {ptr::copy_nonoverlapping(m.data.add(m.currentReadPos),p.cast(),n);}
        m.currentReadPos+=n;
    }
    n
}
unsafe extern "C" fn mem_seek(u:*mut V,n:i32,k:i32)->u32 {
    let m=&mut (*u.cast::<drwav>()).memoryStream;
    if let Some(p)=mempos(m.currentReadPos,m.dataSize,n,k) {m.currentReadPos=p;1} else {0}
}
unsafe extern "C" fn mem_tell(u:*mut V,p:*mut i64)->u32 {
    *p=(*u.cast::<drwav>()).memoryStream.currentReadPos as i64;1
}
export!(drwav_init_memory_ex(w:W,p:*const V,n:usize,c:C,u:*mut V,f:u32,a:A)->u32 {
    if p.is_null() || n==0 || !pre_read(w,Some(mem_read),Some(mem_seek),Some(mem_tell),w.cast(),a) {return 0}
    (*w).memoryStream=drwav__memory_stream {data:p.cast(),dataSize:n,currentReadPos:0};
    init_reader(w,c,u,f).is_some() as u32
});
export!(drwav_init_memory(w:W,p:*const V,n:usize,a:A)->u32 {
    drwav_init_memory_ex(w,p,n,None,null_mut(),0,a)
});
export!(drwav_init_memory_with_metadata(w:W,p:*const V,n:usize,f:u32,a:A)->u32 {
    drwav_init_memory_ex(w,p,n,None,null_mut(),f|2,a)
});
unsafe extern "C" fn file_read(u:*mut V,p:*mut V,n:usize)->usize {fread(p,1,n,u)}
unsafe extern "C" fn file_write(u:*mut V,p:*const V,n:usize)->usize {fwrite(p,1,n,u)}
unsafe extern "C" fn file_seek(u:*mut V,n:i32,k:i32)->u32 {(fseek(u,n as c_long,k)==0) as u32}
unsafe extern "C" fn file_tell(u:*mut V,p:*mut i64)->u32 {
    let n=ftell(u); if n<0 {0} else {*p=n as i64;1}
}
unsafe fn narrow(p:*const c_char,m:*const c_char,_:A)->*mut V {
    if p.is_null() {null_mut()} else {fopen(p,m)}
}
unsafe fn wide(p:*const i32,m:*const c_char,a:A)->*mut V {
    if p.is_null() {return null_mut()}
    let mut state=[0u32;2];
    let mut src=p;
    let n=wcsrtombs(null_mut(),&mut src,0,state.as_mut_ptr().cast());
    let Some(n)=n.checked_add(1) else {return null_mut()};
    let a=callbacks(a);
    let name=a.alloc(n);
    if name.is_null() {return null_mut()}
    src=p;state=[0;2];
    let r=if wcsrtombs(name.cast(),&mut src,n,state.as_mut_ptr().cast())!=usize::MAX && src.is_null() {
        fopen(name.cast(),m)
    } else {null_mut()};
    a.release(name);r
}
unsafe fn file_reader(w:W,p:*mut V,c:C,u:*mut V,f:u32,a:A)->u32 {
    if p.is_null() {return 0}
    let r=drwav_init_ex(w,Some(file_read),Some(file_seek),Some(file_tell),c,p,u,f,a);
    if r==0 {fclose(p);}
    r
}
macro_rules! file_readers {
    ($init:ident,$ex:ident,$meta:ident,$ty:ty,$open:ident) => {
        export!($ex(w:W,p:*const $ty,c:C,u:*mut V,f:u32,a:A)->u32 {
            file_reader(w,$open(p,c"rb".as_ptr(),a),c,u,f,a)
        });
        export!($init(w:W,p:*const $ty,a:A)->u32 {$ex(w,p,None,null_mut(),0,a)});
        export!($meta(w:W,p:*const $ty,f:u32,a:A)->u32 {$ex(w,p,None,null_mut(),f|2,a)});
    };
}
file_readers!(drwav_init_file,drwav_init_file_ex,drwav_init_file_with_metadata,c_char,narrow);
file_readers!(drwav_init_file_w,drwav_init_file_ex_w,drwav_init_file_with_metadata_w,i32,wide);

export!(drwav_read_raw(w:W,n:usize,p:*mut V)->usize {
    if w.is_null() {return 0}
    let f=bpf(w);
    let n=(n as u64).min((*w).bytesRemaining) as usize;
    if f==0 || n==0 {return 0}
    let Some(r)=(*w).onRead else {return 0};
    let mut total=0;
    if !p.is_null() {total=r((*w).pUserData,p,n).min(n);}
    else {
        while total<n {
            let k=(n-total).min(i32::MAX as usize);
            if !seek(w,k as i32,1) {break}
            total+=k;
        }
        let mut b=[0;4096];
        while total<n {
            let k=(n-total).min(b.len());
            let got=read(w,&mut b[..k]);
            total+=got;
            if got<k {break}
        }
    }
    (*w).bytesRemaining-=total as u64;
    (*w).readCursorInPCMFrames=(*w).dataChunkDataSize.wrapping_sub((*w).bytesRemaining)/f as u64;
    total
});
unsafe fn swap(p:*mut V,n:u64,k:usize) {
    if p.is_null() || k<2 {return}
    let p=p.cast::<u8>();
    for i in 0..n as usize {
        let q=p.add(i*k);
        for j in 0..k/2 {ptr::swap(q.add(j),q.add(k-1-j));}
    }
}
export!(drwav_read_pcm_frames_le(w:W,n:u64,p:*mut V)->u64 {
    if w.is_null() || compressed((*w).translatedFormatTag) {return 0}
    let f=bpf(w);
    if f==0 {return 0}
    let n=n.min((*w).totalPCMFrameCount.saturating_sub((*w).readCursorInPCMFrames))
        .min((usize::MAX/f) as u64);
    (drwav_read_raw(w,n as usize*f,p)/f) as u64
});
export!(drwav_read_pcm_frames_be(w:W,n:u64,p:*mut V)->u64 {
    let n=drwav_read_pcm_frames_le(w,n,p);
    if n!=0 {
        let c=(*w).channels as usize;
        if c!=0 {swap(p,n*c as u64,bpf(w)/c);}
    }
    n
});
export!(drwav_read_pcm_frames(w:W,n:u64,p:*mut V)->u64 {
    if w.is_null() {return 0}
    let c=(*w).container;
    let be=c==RIFX || (c==AIFF && (*w).aiff.isLE==0);
    let n=if be {drwav_read_pcm_frames_be(w,n,p)} else {drwav_read_pcm_frames_le(w,n,p)};
    if !p.is_null() && c==AIFF && (*w).translatedFormatTag==1 &&
        (*w).bitsPerSample==8 && (*w).aiff.isUnsigned==0 {
        for j in 0..n as usize*(*w).channels as usize {
            let x=p.cast::<u8>().add(j);
            *x=(*x).wrapping_add(128);
        }
    }
    n
});
const STEPS:[i32;89]=[
    7,8,9,10,11,12,13,14,16,17,19,21,23,25,28,31,34,37,41,45,50,55,60,66,73,80,88,97,107,118,
    130,143,157,173,190,209,230,253,279,307,337,371,408,449,494,544,598,658,724,796,876,963,
    1060,1166,1282,1411,1552,1707,1878,2066,2272,2499,2749,3024,3327,3660,4026,4428,4871,5358,
    5894,6484,7132,7845,8630,9493,10442,11487,12635,13899,15289,16818,18500,20350,22385,24623,
    27086,29794,32767
];
unsafe fn fill_ima(w:W,c:usize)->bool {
    let mut s=(*w).ima;
    if s.bytesRemainingInBlock==0 {
        let mut h=[0;8];
        let n=4*c;
        let align=(*w).fmt.blockAlign as usize;
        if align<n || read(w,&mut h[..n])!=n {return false}
        s.bytesRemainingInBlock=(align-n) as u32;
        if (0..c).any(|j| h[4*j+2]>=89) {
            seek(w,s.bytesRemainingInBlock as i32,1);
            s.bytesRemainingInBlock=0;(*w).ima=s;return false
        }
        for j in 0..c {
            s.predictor[j]=l16(&h,j*4) as i16 as i32;
            s.stepIndex[j]=h[j*4+2] as i32;
            s.cachedFrames[16-c+j]=s.predictor[j];
        }
        s.cachedFrameCount=1;
    } else {
        let mut b=[0;4];
        for j in 0..c {
            if read(w,&mut b)!=4 {
                s.cachedFrameCount=0;(*w).ima=s;return false
            }
            s.bytesRemainingInBlock=s.bytesRemainingInBlock.wrapping_sub(4);
            for k in 0..8 {
                let x=(b[k/2]>>(4*(k%2)))&15;
                let step=STEPS[s.stepIndex[j] as usize];
                let diff=(step>>3)+if x&1!=0 {step>>2} else {0}
                    +if x&2!=0 {step>>1} else {0}+if x&4!=0 {step} else {0};
                s.predictor[j]=(s.predictor[j]+if x&8!=0 {-diff} else {diff}).clamp(-32768,32767);
                s.stepIndex[j]=(s.stepIndex[j]+[-1,-1,-1,-1,2,4,6,8][(x&7) as usize]).clamp(0,88);
                s.cachedFrames[16-8*c+k*c+j]=s.predictor[j];
            }
        }
        s.cachedFrameCount=8;
    }
    (*w).ima=s;true
}
unsafe fn fill_ms(w:W,c:usize)->bool {
    let mut s=(*w).msadpcm;
    if s.bytesRemainingInBlock==0 {
        let mut h=[0;14];
        let n=7*c;
        let align=(*w).fmt.blockAlign as usize;
        if align<n || read(w,&mut h[..n])!=n {return false}
        s.bytesRemainingInBlock=(align-n) as u32;
        for j in 0..c {
            s.predictor[j]=h[j] as u16;
            s.delta[j]=l16(&h,c+2*j) as i16 as i32;
            s.prevFrames[j]=[l16(&h,5*c+2*j) as i16 as i32,l16(&h,3*c+2*j) as i16 as i32];
            s.cachedFrames[4-2*c+j]=s.prevFrames[j][0];
            s.cachedFrames[4-c+j]=s.prevFrames[j][1];
        }
        s.cachedFrameCount=2;
        (*w).msadpcm=s;
        return s.predictor[..c].iter().all(|&x|x<7)
    }
    let mut b=[0];
    if read(w,&mut b)!=1 {return false}
    s.bytesRemainingInBlock-=1;
    let adapt=[230,230,230,230,307,409,512,614,768,614,512,409,307,230,230,230];
    let coeff=[(256,0),(512,-256),(0,0),(192,64),(240,0),(460,-208),(392,-232)];
    for k in 0..2 {
        let j=k%c;
        let x=if k==0 {b[0]>>4} else {b[0]&15};
        let Some(&(a,b))=coeff.get(s.predictor[j] as usize) else {(*w).msadpcm=s;return false};
        let [old,new]=s.prevFrames[j];
        let signed=((x as i8)<<4)>>4;
        let p=((((new*a+old*b)>>8) as i64)+signed as i64*s.delta[j] as i64).clamp(-32768,32767) as i32;
        s.delta[j]=((adapt[x as usize] as i64*s.delta[j] as i64)>>8).clamp(16,i32::MAX as i64) as i32;
        s.prevFrames[j]=[new,p];
        s.cachedFrames[2+k]=p;
    }
    s.cachedFrameCount=(2/c) as u32;
    (*w).msadpcm=s;true
}
unsafe fn adpcm(w:W,n:u64,p:*mut i16)->u64 {
    let c=(*w).channels as usize;
    if c==0 || c>2 {return 0}
    let ima=(*w).translatedFormatTag==17;
    let mut done=0;
    while (*w).readCursorInPCMFrames<(*w).totalPCMFrameCount && done<n {
        if ima {
            if (*w).ima.cachedFrameCount==0 && !fill_ima(w,c) {break}
            let s=&mut (*w).ima;
            let from=16-s.cachedFrameCount as usize*c;
            if !p.is_null() {
                for j in 0..c {p.add(done as usize*c+j).write_unaligned(s.cachedFrames[from+j] as i16);}
            }
            s.cachedFrameCount-=1;
        } else {
            if (*w).msadpcm.cachedFrameCount==0 && !fill_ms(w,c) {break}
            let s=&mut (*w).msadpcm;
            let from=4-s.cachedFrameCount as usize*c;
            if !p.is_null() {
                for j in 0..c {p.add(done as usize*c+j).write_unaligned(s.cachedFrames[from+j] as i16);}
            }
            s.cachedFrameCount-=1;
        }
        (*w).readCursorInPCMFrames+=1;done+=1;
    }
    // The block decoders refill after draining a cache if the caller still wants frames.
    if done<n && done!=0 && (*w).readCursorInPCMFrames==(*w).totalPCMFrameCount {
        if ima && (*w).ima.cachedFrameCount==0 && (*w).ima.bytesRemainingInBlock!=0 {fill_ima(w,c);}
        if !ima && (*w).msadpcm.cachedFrameCount==0 && (*w).msadpcm.bytesRemainingInBlock!=0 {fill_ms(w,c);}
    }
    done
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Out { S16,S32,F32 }
impl Out {
    fn size(self)->usize {if self==Self::S16 {2} else {4}}
    unsafe fn integer(self,p:*mut u8,v:i64) {
        match self {
            Self::S16=>p.cast::<i16>().write_unaligned((v>>48) as i16),
            Self::S32=>p.cast::<i32>().write_unaligned((v>>32) as i32),
            Self::F32=>p.cast::<f32>().write_unaligned((v as f64/9223372036854775808.0) as f32),
        }
    }
    unsafe fn float(self,p:*mut u8,v:f64) {
        match self {
            Self::S16=>p.cast::<i16>().write_unaligned(f16(v)),
            Self::S32=>p.cast::<i32>().write_unaligned(f32i(v)),
            Self::F32=>p.cast::<f32>().write_unaligned(v as f32),
        }
    }
}
unsafe fn decode(w:W,n:u64,p:*mut V,o:Out)->u64 {
    if w.is_null() || n==0 {return 0}
    let t=(*w).translatedFormatTag;
    let c=(*w).channels as usize;
    if c==0 {return 0}
    if p.is_null() {
        return if compressed(t) {adpcm(w,n,null_mut())} else {drwav_read_pcm_frames(w,n,p)}
    }
    let n=n.min((usize::MAX/c/o.size()) as u64);
    let bits=(*w).bitsPerSample;
    if (t==1 && ((bits==16 && o==Out::S16) || (bits==32 && o==Out::S32))) ||
        (t==3 && bits==32 && o==Out::F32) {return drwav_read_pcm_frames(w,n,p)}
    if !matches!(t,1|2|3|6|7|17) {return 0}
    let mut done=0;
    let mut p=p.cast::<u8>();
    if compressed(t) {
        if o==Out::S16 {return adpcm(w,n,p.cast())}
        let mut b=[0i16;2048];
        while done<n {
            let k=adpcm(w,(n-done).min((b.len()/c) as u64),b.as_mut_ptr());
            if k==0 {break}
            for &v in &b[..k as usize*c] {
                o.integer(p,(v as i64)<<48);p=p.add(o.size());
            }
            done+=k;
        }
    } else {
        let f=bpf(w);
        if f==0 || f%c!=0 {return 0}
        let k=f/c;
        let mut b=[0u8;4096];
        while done<n {
            let got=drwav_read_pcm_frames(w,(n-done).min((b.len()/f) as u64),b.as_mut_ptr().cast());
            if got==0 {break}
            for s in b[..got as usize*f].chunks_exact(k) {
                match t {
                    3=>o.float(p,match k {4=>f32::from_bits(l32(s,0)) as f64,8=>f64::from_bits(u64at(s,0)),_=>0.0}),
                    6|7=>o.integer(p,((if t==6 {alaw(s[0])} else {mulaw(s[0])}) as i64)<<48),
                    _=>{
                        let mut v=[0;8];
                        if k==1 {v[7]=s[0]^128;}
                        else if k<=8 {v[8-k..].copy_from_slice(s);}
                        o.integer(p,i64::from_le_bytes(v));
                    }
                }
                p=p.add(o.size());
            }
            done+=got;
        }
    }
    done
}
macro_rules! typed {
    ($native:ident,$le:ident,$be:ident,$ty:ty,$out:ident) => {
        export!($native(w:W,n:u64,p:*mut $ty)->u64 {decode(w,n,p.cast(),Out::$out)});
        export!($le(w:W,n:u64,p:*mut $ty)->u64 {$native(w,n,p)});
        export!($be(w:W,n:u64,p:*mut $ty)->u64 {
            let n=$native(w,n,p);
            if n!=0 {swap(p.cast(),n*(*w).channels as u64,size_of::<$ty>());}
            n
        });
    };
}
typed!(drwav_read_pcm_frames_s16,drwav_read_pcm_frames_s16le,drwav_read_pcm_frames_s16be,i16,S16);
typed!(drwav_read_pcm_frames_s32,drwav_read_pcm_frames_s32le,drwav_read_pcm_frames_s32be,i32,S32);
typed!(drwav_read_pcm_frames_f32,drwav_read_pcm_frames_f32le,drwav_read_pcm_frames_f32be,f32,F32);
unsafe fn rewind_data(w:W)->bool {
    if !seek(w,(*w).dataChunkDataPos as i32,0) {return false}
    (*w).readCursorInPCMFrames=0;
    (*w).bytesRemaining=(*w).dataChunkDataSize;
    match (*w).translatedFormatTag {2=>(*w).msadpcm=zeroed(),17=>(*w).ima=zeroed(),_=>()}
    true
}
export!(drwav_seek_to_pcm_frame(w:W,n:u64)->u32 {
    if w.is_null() || (*w).onSeek.is_none() || (*w).onWrite.is_some() {return 0}
    if (*w).totalPCMFrameCount==0 {return 1}
    let n=n.min((*w).totalPCMFrameCount);
    if compressed((*w).translatedFormatTag) {
        if n<(*w).readCursorInPCMFrames && !rewind_data(w) {return 0}
        let c=(*w).channels as u64;
        if c==0 {return 0}
        while n>(*w).readCursorInPCMFrames {
            let k=(n-(*w).readCursorInPCMFrames).min(2048/c);
            if adpcm(w,k,null_mut())!=k {return 0}
        }
        return 1
    }
    let f=bpf(w) as u64;
    if f==0 {return 0}
    let pos=(*w).dataChunkDataSize.wrapping_sub((*w).bytesRemaining);
    let Some(target)=n.checked_mul(f) else {return 0};
    (*w).readCursorInPCMFrames=pos/f;
    let mut left=if pos<target {target-pos} else {if !rewind_data(w) {return 0} target};
    while left!=0 {
        let k=left.min(i32::MAX as u64);
        if !seek(w,k as i32,1) {return 0}
        (*w).bytesRemaining=(*w).bytesRemaining.wrapping_sub(k);
        (*w).readCursorInPCMFrames=(*w).dataChunkDataSize.wrapping_sub((*w).bytesRemaining)/f;
        left-=k;
    }
    1
});
macro_rules! query {
    ($name:ident,$field:ident) => {
        export!($name(w:W,p:*mut u64)->i32 {
            if p.is_null() {return -2}
            *p=0;
            if w.is_null() {return -2}
            *p=(*w).$field;
            0
        });
    };
}
query!(drwav_get_cursor_in_pcm_frames,readCursorInPCMFrames);
query!(drwav_get_length_in_pcm_frames,totalPCMFrameCount);

unsafe fn write(w:W,b:&[u8])->usize {
    (*w).onWrite.map_or(0,|f|f((*w).pUserData,b.as_ptr().cast(),b.len()).min(b.len()))
}
struct Writer { w:W, n:u64 }
impl Writer {
    unsafe fn bytes(&mut self,b:&[u8]) {self.n+=if self.w.is_null() {b.len()} else {write(self.w,b)} as u64;}
    unsafe fn raw(&mut self,p:*const u8,n:usize) {
        if self.w.is_null() {self.n+=n as u64;}
        else if n!=0 {
            if p.is_null() {
                let b=[0;256];let mut left=n;
                while left!=0 {let k=left.min(b.len());self.bytes(&b[..k]);left-=k;}
            } else {self.bytes(slice::from_raw_parts(p,n));}
        } else {self.bytes(&[]);}
    }
    unsafe fn fixed(&mut self,p:*const c_char,n:usize) {
        if self.w.is_null() {self.n+=n as u64;return}
        let mut k=0;
        if !p.is_null() {while k<n && *p.add(k)!=0 {k+=1;}}
        self.raw(p.cast(),k);
        for _ in k..n {self.bytes(&[0]);}
    }
    unsafe fn u16(&mut self,n:u16) {self.bytes(&n.to_le_bytes());}
    unsafe fn u32(&mut self,n:u32) {self.bytes(&n.to_le_bytes());}
    unsafe fn u64(&mut self,n:u64) {self.bytes(&n.to_le_bytes());}
    unsafe fn head(&mut self,id:&[u8;4],n:u32) {self.bytes(id);self.u32(n);}
    unsafe fn text(&mut self,p:*const c_char,n:u32) {
        if n!=0 {self.raw(p.cast(),n as usize);self.bytes(&[0]);}
    }
}
fn plus_text(n:u32)->u32 {if n==0 {0} else {n.wrapping_add(1)}}
unsafe fn list_item(m:&drwav_metadata,loc:i32)->Option<([u8;4],u32,bool)> {
    let t=m.r#type;
    let d=m.data;
    if t==1 && d.unknown.chunkLocation==loc {
        let u=d.unknown;
        Some((u.id,u.dataSizeInBytes,loc==3 || u.dataSizeInBytes!=0))
    } else if loc==2 && t>0 && t.count_ones()==1 && (9..23).contains(&t.trailing_zeros()) {
        let n=d.infoText.stringLength;
        Some((INFO[(t.trailing_zeros()-9) as usize],n.wrapping_add(1),n!=0))
    } else if loc==3 {
        match t {
            64|128=>{let n=d.labelOrNote.stringLength;Some((if t==64 {*b"labl"} else {*b"note"},4+plus_text(n),n!=0))}
            256=>Some((*b"ltxt",20+plus_text(d.labelledCueRegion.stringLength),true)),
            _=>None
        }
    } else {None}
}
unsafe fn metadata_write(w:W,m:M,n:u32)->u64 {
    if m.is_null() || n==0 {return 0}
    let items=slice::from_raw_parts(m,n as usize);
    let mut o=Writer{w,n:0};
    for m in items {
        let d=m.data;
        let n=match m.r#type {
            1 if d.unknown.chunkLocation==1=>{
                let x=d.unknown;
                o.head(&x.id,x.dataSizeInBytes);o.raw(x.pData,x.dataSizeInBytes as usize);x.dataSizeInBytes
            }
            2=>{
                let x=d.smpl;
                let n=36u32.wrapping_add(24u32.wrapping_mul(x.sampleLoopCount)).wrapping_add(x.samplerSpecificDataSizeInBytes);
                o.head(b"smpl",n);
                for v in [x.manufacturerId,x.productId,x.samplePeriodNanoseconds,x.midiUnityNote,x.midiPitchFraction,
                    x.smpteFormat,x.smpteOffset,x.sampleLoopCount,x.samplerSpecificDataSizeInBytes] {o.u32(v);}
                if w.is_null() {o.n+=24*x.sampleLoopCount as u64;}
                else {
                    for i in 0..x.sampleLoopCount as usize {
                        let l=x.pLoops.add(i).read();
                        for v in [l.cuePointId,l.r#type,l.firstSampleOffset,l.lastSampleOffset,l.sampleFraction,l.playCount] {o.u32(v);}
                    }
                }
                if x.samplerSpecificDataSizeInBytes!=0 {o.raw(x.pSamplerSpecificData,x.samplerSpecificDataSizeInBytes as usize);}
                n
            }
            4=>{
                let x=d.inst;
                o.head(b"inst",7);
                for v in [x.midiUnityNote,x.fineTuneCents,x.gainDecibels,x.lowNote,x.highNote,x.lowVelocity,x.highVelocity] {
                    o.bytes(&[v as u8]);
                }
                7
            }
            8=>{
                let x=d.cue;
                let n=4u32.wrapping_add(24u32.wrapping_mul(x.cuePointCount));
                o.head(b"cue ",n);o.u32(x.cuePointCount);
                if w.is_null() {o.n+=24*x.cuePointCount as u64;}
                else {
                    for i in 0..x.cuePointCount as usize {
                        let q=x.pCuePoints.add(i).read();
                        o.u32(q.id);o.u32(q.playOrderPosition);o.bytes(&q.dataChunkId);
                        o.u32(q.chunkStart);o.u32(q.blockStart);o.u32(q.sampleOffset);
                    }
                }
                n
            }
            16=>{
                let x=d.acid;
                o.head(b"acid",24);o.u32(x.flags);o.u16(x.midiUnityNote);o.u16(x.reserved1);
                o.u32(x.reserved2.to_bits());o.u32(x.numBeats);o.u16(x.meterDenominator);
                o.u16(x.meterNumerator);o.u32(x.tempo.to_bits());24
            }
            32=>{
                let x=d.bext;
                let n=602u32.wrapping_add(x.codingHistorySize);
                o.head(b"bext",n);o.fixed(x.pDescription,256);o.fixed(x.pOriginatorName,32);
                o.fixed(x.pOriginatorReference,32);
                o.raw(x.pOriginationDate.as_ptr().cast(),10);o.raw(x.pOriginationTime.as_ptr().cast(),8);
                o.u32(x.timeReference as u32);o.u32((x.timeReference>>32) as u32);
                o.u16(x.version);o.raw(x.pUMID,64);
                for v in [x.loudnessValue,x.loudnessRange,x.maxTruePeakLevel,x.maxMomentaryLoudness,x.maxShortTermLoudness] {o.u16(v);}
                o.bytes(&[0;180]);
                if x.codingHistorySize!=0 {o.raw(x.pCodingHistory.cast(),x.codingHistorySize as usize);}
                n
            }
            _=>continue
        };
        if n%2!=0 {o.bytes(&[0]);}
    }
    for loc in [2,3] {
        let mut present=false;
        let mut size=4u32;
        for m in items {
            if let Some((_,n,_))=list_item(m,loc) {present=true;size=size.wrapping_add(8).wrapping_add(n).wrapping_add(n%2);}
        }
        if !present {continue}
        o.head(b"LIST",size);o.bytes(if loc==2 {b"INFO"} else {b"adtl"});
        for m in items {
            let Some((id,n,true))=list_item(m,loc) else {continue};
            let d=m.data;
            o.head(&id,n);
            match m.r#type {
                1=>o.raw(d.unknown.pData,n as usize),
                64|128=>{let x=d.labelOrNote;o.u32(x.cuePointId);o.text(x.pString,x.stringLength);}
                256=>{
                    let x=d.labelledCueRegion;
                    o.u32(x.cuePointId);o.u32(x.sampleLength);o.bytes(&x.purposeId);
                    o.u16(x.country);o.u16(x.language);o.u16(x.dialect);o.u16(x.codePage);
                    o.text(x.pString,x.stringLength);
                }
                _=>o.text(d.infoText.pString,d.infoText.stringLength)
            }
            if n%2!=0 {o.bytes(&[0]);}
        }
    }
    o.n
}
unsafe fn riff_size(c:i32,n:u64,m:M,k:u32)->u64 {
    let pad=padding(c,n);
    if c==W64 {return 104u64.wrapping_add(n).wrapping_add(pad)}
    let base=if c==RF64 {72u64} else {36u64};
    base.saturating_add(metadata_write(null_mut(),m,k)).saturating_add(n).saturating_add(pad).min(u32::MAX as u64)
}
export!(drwav_target_write_size_bytes(f:F,n:u64,m:M,k:u32)->u64 {
    let Some(f)=f.as_ref() else {return 0};
    let product=(n as i64).wrapping_mul(f.channels as i64).wrapping_mul(f.bitsPerSample as i64);
    let n: u64;
    // Use the caller's MXCSR and execute only the conversion taken by C.
    // The scaled signed product is at most 2^60, so C's >= 2^63 path is unreachable.
    unsafe {
        core::arch::asm!(
            "cvtsi2sd {value}, {product}",
            "mulsd {value}, {scale}",
            "cvttsd2si {bytes}, {value}",
            value = out(xmm_reg) _,
            product = in(reg) product,
            scale = in(xmm_reg) 0.125_f64,
            bytes = lateout(reg) n,
            options(nostack),
        );
    }
    match f.container {
        RIFF|RF64=>8_u64.wrapping_add(riff_size(f.container,n,m,k)),
        W64=>riff_size(W64,n,m,k),
        _=>0
    }
});
unsafe fn pre_write(w:W,f:F,seq:bool,o:O,s:S,u:*mut V,a:A)->bool {
    let Some(f)=f.as_ref() else {return false};
    if w.is_null() || o.is_none() || (!seq && s.is_none()) || f.channels==0 || matches!(f.format,2|17|0xfffe) {
        return false
    }
    let a=callbacks(a);
    w.write(zeroed());
    (*w).onWrite=o;(*w).onSeek=s;(*w).pUserData=u;(*w).allocationCallbacks=a;
    if !a.valid() {return false}
    (*w).fmt=drwav_fmt {
        formatTag:f.format as u16,channels:f.channels as u16,sampleRate:f.sampleRate,
        avgBytesPerSec:f.bitsPerSample.wrapping_mul(f.sampleRate).wrapping_mul(f.channels)/8,
        blockAlign:(f.channels.wrapping_mul(f.bitsPerSample)/8) as u16,bitsPerSample:f.bitsPerSample as u16,
        ..zeroed()
    };
    (*w).isSequentialWrite=seq as u32;
    true
}
unsafe fn write_header(w:W,f:F,samples:u64)->bool {
    let f=&*f;
    let fmt=(*w).fmt;
    let c=f.container;
    let seq=(*w).isSequentialWrite!=0;
    let n=if seq {samples.wrapping_mul(fmt.bitsPerSample as u64)/8} else {0};
    if c==RIFF && n>u32::MAX as u64-36 {return false}
    (*w).dataChunkDataSizeTargetWrite=n;
    let mut o=Writer{w,n:0};
    match c {
        RIFF=>{o.head(b"RIFF",36+n as u32);o.bytes(b"WAVE");}
        RF64=>{
            o.head(b"RF64",u32::MAX);o.bytes(b"WAVE");
            o.head(b"ds64",28);o.u64(36+n);o.u64(n);o.u64(samples/f.channels as u64);o.u32(0);
        }
        W64=>{
            let mut g=[0;16];g[..4].copy_from_slice(b"riff");g[4..].copy_from_slice(&RG);
            o.bytes(&g);o.u64(104+n);g[..4].copy_from_slice(b"wave");g[4..].copy_from_slice(&WG);o.bytes(&g);
        }
        _=>return false
    }
    let mut g=[0;16];g[4..].copy_from_slice(&WG);
    if c==W64 {
        g[..4].copy_from_slice(b"fmt ");o.bytes(&g);o.u64(40);
    } else {o.head(b"fmt ",16);}
    o.u16(fmt.formatTag);o.u16(fmt.channels);o.u32(fmt.sampleRate);
    o.u32(fmt.avgBytesPerSec);o.u16(fmt.blockAlign);o.u16(fmt.bitsPerSample);
    if !seq && matches!(c,RIFF|RF64) {o.n+=metadata_write(w,(*w).pMetadata,(*w).metadataCount);}
    (*w).dataChunkDataPos=o.n;
    if c==W64 {
        g[..4].copy_from_slice(b"data");o.bytes(&g);o.u64(24+n);
    } else {o.head(b"data",if c==RF64 {u32::MAX} else {n as u32});}
    (*w).dataChunkDataPos=o.n;
    (*w).container=c;(*w).channels=fmt.channels;(*w).sampleRate=fmt.sampleRate;
    (*w).bitsPerSample=fmt.bitsPerSample;(*w).translatedFormatTag=fmt.formatTag;
    true
}
unsafe fn samples(f:F,n:u64)->u64 {n.wrapping_mul((*f).channels as u64)}
export!(drwav_init_write_with_metadata(w:W,f:F,o:O,s:S,u:*mut V,a:A,m:M,k:u32)->u32 {
    if !pre_write(w,f,false,o,s,u,a) {return 0}
    (*w).pMetadata=m;(*w).metadataCount=k;
    write_header(w,f,0) as u32
});
export!(drwav_init_write(w:W,f:F,o:O,s:S,u:*mut V,a:A)->u32 {
    drwav_init_write_with_metadata(w,f,o,s,u,a,null_mut(),0)
});
export!(drwav_init_write_sequential(w:W,f:F,n:u64,o:O,u:*mut V,a:A)->u32 {
    (pre_write(w,f,true,o,None,u,a) && write_header(w,f,n)) as u32
});
export!(drwav_init_write_sequential_pcm_frames(w:W,f:F,n:u64,o:O,u:*mut V,a:A)->u32 {
    if f.is_null() {0} else {drwav_init_write_sequential(w,f,samples(f,n),o,u,a)}
});

unsafe extern "C" fn mem_write(u:*mut V,p:*const V,n:usize)->usize {
    let w=u.cast::<drwav>();
    let m=&mut (*w).memoryStreamWrite;
    let Some(end)=m.currentWritePos.checked_add(n) else {return 0};
    if end>m.dataCapacity {
        let cap=if m.dataCapacity==0 {256} else {m.dataCapacity.saturating_mul(2)}.max(end);
        let q=(*w).allocationCallbacks.grow(*m.ppData,cap,m.dataCapacity);
        if q.is_null() {return 0}
        *m.ppData=q;m.dataCapacity=cap;
    }
    if n!=0 {ptr::copy_nonoverlapping(p.cast::<u8>(),(*m.ppData).cast::<u8>().add(m.currentWritePos),n);}
    m.currentWritePos=end;m.dataSize=m.dataSize.max(end);*m.pDataSize=m.dataSize;
    n
}
unsafe extern "C" fn mem_write_seek(u:*mut V,n:i32,k:i32)->u32 {
    let m=&mut (*u.cast::<drwav>()).memoryStreamWrite;
    if let Some(p)=mempos(m.currentWritePos,m.dataSize,n,k) {m.currentWritePos=p;1} else {0}
}
unsafe fn mem_writer(w:W,p:*mut *mut V,z:*mut usize,f:F,n:u64,seq:bool,a:A)->u32 {
    if p.is_null() || z.is_null() {return 0}
    *p=null_mut();*z=0;
    if !pre_write(w,f,seq,Some(mem_write),Some(mem_write_seek),w.cast(),a) {return 0}
    (*w).memoryStreamWrite.ppData=p;(*w).memoryStreamWrite.pDataSize=z;
    write_header(w,f,n) as u32
}
export!(drwav_init_memory_write(w:W,p:*mut *mut V,z:*mut usize,f:F,a:A)->u32 {
    mem_writer(w,p,z,f,0,false,a)
});
export!(drwav_init_memory_write_sequential(w:W,p:*mut *mut V,z:*mut usize,f:F,n:u64,a:A)->u32 {
    mem_writer(w,p,z,f,n,true,a)
});
export!(drwav_init_memory_write_sequential_pcm_frames(w:W,p:*mut *mut V,z:*mut usize,f:F,n:u64,a:A)->u32 {
    if f.is_null() {0} else {mem_writer(w,p,z,f,samples(f,n),true,a)}
});
unsafe fn file_writer(w:W,p:*mut V,f:F,n:u64,seq:bool,a:A)->u32 {
    if p.is_null() {return 0}
    if pre_write(w,f,seq,Some(file_write),Some(file_seek),p,a) && write_header(w,f,n) {1}
    else {fclose(p);0}
}
macro_rules! file_writers {
    ($init:ident,$seq:ident,$frames:ident,$ty:ty,$open:ident) => {
        export!($init(w:W,p:*const $ty,f:F,a:A)->u32 {
            file_writer(w,$open(p,c"wb".as_ptr(),a),f,0,false,a)
        });
        export!($seq(w:W,p:*const $ty,f:F,n:u64,a:A)->u32 {
            file_writer(w,$open(p,c"wb".as_ptr(),a),f,n,true,a)
        });
        export!($frames(w:W,p:*const $ty,f:F,n:u64,a:A)->u32 {
            if f.is_null() {0} else {$seq(w,p,f,samples(f,n),a)}
        });
    };
}
file_writers!(drwav_init_file_write,drwav_init_file_write_sequential,drwav_init_file_write_sequential_pcm_frames,c_char,narrow);
file_writers!(drwav_init_file_write_w,drwav_init_file_write_sequential_w,drwav_init_file_write_sequential_pcm_frames_w,i32,wide);

unsafe fn write_pad(w:W)->i32 {
    let n=padding((*w).container,(*w).dataChunkDataSize) as usize;
    if n!=0 {write(w,&[0;8][..n]);}
    n as i32
}
unsafe fn patch(w:W) {
    let c=(*w).container;
    let n=(*w).dataChunkDataSize;
    let pos=(*w).dataChunkDataPos as i32;
    let mut o=Writer{w,n:0};
    match c {
        RIFF=>{
            if seek(w,4,0) {o.u32(riff_size(c,n,(*w).pMetadata,(*w).metadataCount) as u32);}
            if seek(w,pos.wrapping_sub(4),0) {o.u32(n.min(u32::MAX as u64) as u32);}
        }
        W64=>{
            if seek(w,16,0) {o.u64(riff_size(c,n,null_mut(),0));}
            if seek(w,pos.wrapping_sub(8),0) {o.u64(n.wrapping_add(24));}
        }
        RF64=>{
            if seek(w,20,0) {o.u64(riff_size(c,n,(*w).pMetadata,(*w).metadataCount));}
            if seek(w,28,0) {o.u64(n);}
        }
        _=>()
    }
}
export!(drwav_write_raw(w:W,n:usize,p:*const V)->usize {
    if w.is_null() || n==0 || p.is_null() {return 0}
    let Some(f)=(*w).onWrite else {return 0};
    let got=f((*w).pUserData,p,n).min(n);
    (*w).dataChunkDataSize=(*w).dataChunkDataSize.wrapping_add(got as u64);
    if (*w).isSequentialWrite==0 {
        let pad=write_pad(w);
        patch(w);seek(w,-pad,2);
    }
    got
});
unsafe fn write_frames(w:W,n:u64,p:*const V,be:bool)->u64 {
    if w.is_null() || p.is_null() || n==0 {return 0}
    let channels=(*w).channels as u64;
    let bits=(*w).bitsPerSample as u64;
    if channels==0 || bits==0 {return 0}
    let Some(total)=n.checked_mul(channels).and_then(|x|x.checked_mul(bits)).map(|x|x/8)
        .and_then(|x|usize::try_from(x).ok()) else {return 0};
    let mut done=0;
    let p=p.cast::<u8>();
    if be {
        let k=bpf(w)/channels as usize;
        if k==0 || k>4096 {return 0}
        let mut b=[0;4096];
        while done<total {
            let n=(total-done).min(b.len()/k*k);
            ptr::copy_nonoverlapping(p.add(done),b.as_mut_ptr(),n);
            for s in b[..n].chunks_exact_mut(k) {s.reverse();}
            let n=drwav_write_raw(w,n,b.as_ptr().cast());
            if n==0 {break}
            done+=n;
        }
    } else {
        while done<total {
            let n=drwav_write_raw(w,total-done,p.add(done).cast());
            if n==0 {break}
            done+=n;
        }
    }
    (done as u64).wrapping_mul(8)/bits/channels
}
export!(drwav_write_pcm_frames(w:W,n:u64,p:*const V)->u64 {write_frames(w,n,p,false)});
export!(drwav_write_pcm_frames_le(w:W,n:u64,p:*const V)->u64 {write_frames(w,n,p,false)});
export!(drwav_write_pcm_frames_be(w:W,n:u64,p:*const V)->u64 {write_frames(w,n,p,true)});
export!(drwav_uninit(w:W)->i32 {
    if w.is_null() {return -2}
    let mut res=0;
    if (*w).onWrite.is_some() {
        if (*w).isSequentialWrite!=0 {
            write_pad(w);
            if (*w).dataChunkDataSize!=(*w).dataChunkDataSizeTargetWrite {res=-10;}
        }
    } else {(*w).allocationCallbacks.release((*w).pMetadata.cast());}
    if (*w).onRead.is_some_and(|f|std::ptr::fn_addr_eq(f,file_read as unsafe extern "C" fn(*mut V,*mut V,usize)->usize)) ||
        (*w).onWrite.is_some_and(|f|std::ptr::fn_addr_eq(f,file_write as unsafe extern "C" fn(*mut V,*const V,usize)->usize)) {
        fclose((*w).pUserData);
    }
    res
});

unsafe fn all<T>(c:*mut u32,r:*mut u32,n:*mut u64,o:Out,init:impl FnOnce(W)->u32)->*mut T {
    put(c,0);put(r,0);put(n,0);
    let mut wav=MaybeUninit::<drwav>::uninit();
    let w=wav.as_mut_ptr();
    if init(w)==0 {return null_mut()}
    let frames=(*w).totalPCMFrameCount;
    let ch=(*w).channels as u32;
    let rate=(*w).sampleRate;
    let a=(*w).allocationCallbacks;
    let size=frames.checked_mul(ch as u64).and_then(|x|x.checked_mul(size_of::<T>() as u64))
        .and_then(|x|usize::try_from(x).ok());
    let p=size.map_or(null_mut(),|x|a.alloc(x));
    if p.is_null() {drwav_uninit(w);return null_mut()}
    if decode(w,frames,p,o)!=frames {
        a.release(p);drwav_uninit(w);return null_mut()
    }
    drwav_uninit(w);
    put(r,rate);put(c,ch);put(n,frames);
    p.cast()
}
macro_rules! open_all {
    ($cb:ident,$fi:ident,$wide:ident,$mem:ident,$ty:ty,$out:ident) => {
        export!($cb(rd:R,s:S,t:T,u:*mut V,c:*mut u32,r:*mut u32,n:*mut u64,a:A)->*mut $ty {
            all(c,r,n,Out::$out,|w|drwav_init(w,rd,s,t,u,a))
        });
        export!($fi(p:*const c_char,c:*mut u32,r:*mut u32,n:*mut u64,a:A)->*mut $ty {
            all(c,r,n,Out::$out,|w|drwav_init_file(w,p,a))
        });
        export!($wide(p:*const i32,c:*mut u32,r:*mut u32,n:*mut u64,a:A)->*mut $ty {
            all(c,r,n,Out::$out,|w|drwav_init_file_w(w,p,a))
        });
        export!($mem(p:*const V,z:usize,c:*mut u32,r:*mut u32,n:*mut u64,a:A)->*mut $ty {
            all(c,r,n,Out::$out,|w|drwav_init_memory(w,p,z,a))
        });
    };
}
open_all!(drwav_open_and_read_pcm_frames_s16,drwav_open_file_and_read_pcm_frames_s16,
    drwav_open_file_and_read_pcm_frames_s16_w,drwav_open_memory_and_read_pcm_frames_s16,i16,S16);
open_all!(drwav_open_and_read_pcm_frames_s32,drwav_open_file_and_read_pcm_frames_s32,
    drwav_open_file_and_read_pcm_frames_s32_w,drwav_open_memory_and_read_pcm_frames_s32,i32,S32);
open_all!(drwav_open_and_read_pcm_frames_f32,drwav_open_file_and_read_pcm_frames_f32,
    drwav_open_file_and_read_pcm_frames_f32_w,drwav_open_memory_and_read_pcm_frames_f32,f32,F32);
