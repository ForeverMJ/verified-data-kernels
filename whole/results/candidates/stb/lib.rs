#![crate_type = "cdylib"]
#![deny(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_int};
use std::mem::MaybeUninit;
use std::slice;

const FAST_BITS: usize = 9;
const FAST_SIZE: usize = 1 << FAST_BITS;
const MAX_SYMBOLS: usize = 288;

struct BitReader<'a> {
    input: &'a [u8],
    pos: usize,
    buffer: u32,
    bits: u32,
    hit_eof_once: bool,
}

impl<'a> BitReader<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            pos: 0,
            buffer: 0,
            bits: 0,
            hit_eof_once: false,
        }
    }

    fn byte(&mut self) -> u8 {
        match self.input.get(self.pos) {
            Some(&byte) => {
                self.pos += 1;
                byte
            }
            None => 0,
        }
    }

    fn fill(&mut self) {
        while self.bits <= 24 {
            let byte = self.byte();
            self.buffer |= u32::from(byte) << self.bits;
            self.bits += 8;
        }
    }

    fn drop_bits(&mut self, count: u32) {
        self.buffer >>= count;
        self.bits -= count;
    }

    fn receive(&mut self, count: u32) -> usize {
        if self.bits < count {
            self.fill();
        }
        let value = self.buffer & ((1u32 << count) - 1);
        self.drop_bits(count);
        value as usize
    }

    fn prepare_huffman(&mut self) -> Option<()> {
        if self.bits < 16 {
            if self.pos == self.input.len() {
                if self.hit_eof_once {
                    return None;
                }
                // Match stb's one-time padding for speculative Huffman lookup.
                self.hit_eof_once = true;
                self.bits += 16;
            } else {
                self.fill();
            }
        }
        Some(())
    }

    fn stored_payload(&mut self) -> Option<&'a [u8]> {
        self.drop_bits(self.bits & 7);

        let mut header = [0u8; 4];
        for byte in &mut header {
            if self.bits != 0 {
                *byte = self.buffer as u8;
                self.drop_bits(8);
            } else {
                *byte = self.byte();
            }
        }

        let length = u16::from_le_bytes([header[0], header[1]]);
        let complement = u16::from_le_bytes([header[2], header[3]]);
        if complement != !length {
            return None;
        }

        let end = self.pos.checked_add(usize::from(length))?;
        let payload = self.input.get(self.pos..end)?;
        self.pos = end;
        Some(payload)
    }
}

struct Huffman {
    fast: [u16; FAST_SIZE],
    first_code: [u32; 16],
    first_symbol: [usize; 16],
    max_code: [u32; 16],
    sizes: [u8; MAX_SYMBOLS],
    symbols: [u16; MAX_SYMBOLS],
}

impl Huffman {
    fn build(lengths: &[u8]) -> Option<Self> {
        if lengths.len() > MAX_SYMBOLS {
            return None;
        }

        let mut counts = [0u32; 16];
        for &length in lengths {
            if length != 0 {
                *counts.get_mut(usize::from(length))? += 1;
            }
        }

        let mut tree = Self {
            fast: [0; FAST_SIZE],
            first_code: [0; 16],
            first_symbol: [0; 16],
            max_code: [0; 16],
            sizes: [0; MAX_SYMBOLS],
            symbols: [0; MAX_SYMBOLS],
        };

        let mut code = 0u32;
        let mut symbol_index = 0;
        for size in 1..=15 {
            tree.first_code[size] = code;
            tree.first_symbol[size] = symbol_index;
            code += counts[size];
            if code > (1u32 << size) {
                return None;
            }
            tree.max_code[size] = code << (16 - size);
            code <<= 1;
            symbol_index += counts[size] as usize;
        }

        let mut next_code = tree.first_code;
        for (symbol, &length) in lengths.iter().enumerate() {
            let size = usize::from(length);
            if size == 0 {
                continue;
            }

            let code = next_code[size];
            next_code[size] += 1;
            let index = tree.first_symbol[size] + (code - tree.first_code[size]) as usize;
            tree.sizes[index] = length;
            tree.symbols[index] = symbol as u16;

            if size <= FAST_BITS {
                let reversed = ((code as u16).reverse_bits() >> (16 - size)) as usize;
                let entry = (u16::from(length) << FAST_BITS) | symbol as u16;
                for index in (reversed..FAST_SIZE).step_by(1 << size) {
                    tree.fast[index] = entry;
                }
            }
        }

        Some(tree)
    }

    fn decode(&self, reader: &mut BitReader<'_>) -> Option<usize> {
        reader.prepare_huffman()?;

        let entry = self.fast[reader.buffer as usize & (FAST_SIZE - 1)];
        if entry != 0 {
            reader.drop_bits(u32::from(entry >> FAST_BITS));
            return Some(usize::from(entry) & (FAST_SIZE - 1));
        }

        let reversed = u32::from((reader.buffer as u16).reverse_bits());
        for size in (FAST_BITS + 1)..=15 {
            if reversed < self.max_code[size] {
                let code = reversed >> (16 - size);
                let offset = code.checked_sub(self.first_code[size])? as usize;
                let index = self.first_symbol[size] + offset;
                if self.sizes.get(index).copied()? != size as u8 {
                    return None;
                }
                reader.drop_bits(size as u32);
                return Some(usize::from(self.symbols[index]));
            }
        }
        None
    }
}

fn fixed_trees() -> Option<(Huffman, Huffman)> {
    let mut lengths = [8u8; MAX_SYMBOLS];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Some((Huffman::build(&lengths)?, Huffman::build(&[5; 32])?))
}

fn dynamic_trees(reader: &mut BitReader<'_>) -> Option<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];

    let literal_count = reader.receive(5) + 257;
    let distance_count = reader.receive(5) + 1;
    let code_count = reader.receive(4) + 4;
    let total = literal_count + distance_count;

    let mut code_lengths = [0u8; 19];
    for &index in &ORDER[..code_count] {
        code_lengths[index] = reader.receive(3) as u8;
    }
    let code_tree = Huffman::build(&code_lengths)?;

    let mut lengths = [0u8; MAX_SYMBOLS + 32];
    let mut pos = 0usize;
    while pos < total {
        let (value, count) = match code_tree.decode(reader)? {
            value @ 0..=15 => (value as u8, 1),
            16 => {
                let count = reader.receive(2) + 3;
                let prev = pos.checked_sub(1)?;
                (lengths[prev], count)
            }
            17 => (0, reader.receive(3) + 3),
            18 => (0, reader.receive(7) + 11),
            _ => return None,
        };

        if count > total - pos {
            return None;
        }
        lengths[pos..pos + count].fill(value);
        pos += count;
    }

    Some((
        Huffman::build(&lengths[..literal_count])?,
        Huffman::build(&lengths[literal_count..total])?,
    ))
}

const LENGTH_BASE: [usize; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99,
    115, 131, 163, 195, 227, 258,
];
const LENGTH_EXTRA: [u32; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DISTANCE_BASE: [usize; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025,
    1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DISTANCE_EXTRA: [u32; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11,
    12, 12, 13, 13,
];

fn compressed_block(
    reader: &mut BitReader<'_>,
    output: &mut [MaybeUninit<u8>],
    written: &mut usize,
    literals: &Huffman,
    distances: &Huffman,
) -> Option<()> {
    loop {
        match literals.decode(reader)? {
            literal @ 0..=255 => {
                output.get_mut(*written)?.write(literal as u8);
                *written += 1;
            }
            256 => {
                return if reader.hit_eof_once && reader.bits < 16 {
                    None
                } else {
                    Some(())
                };
            }
            symbol @ 257..=285 => {
                let index = symbol - 257;
                let length = LENGTH_BASE[index] + reader.receive(LENGTH_EXTRA[index]);
                let index = distances.decode(reader)?;
                let base = *DISTANCE_BASE.get(index)?;
                let distance = base + reader.receive(DISTANCE_EXTRA[index]);

                if distance > *written || length > output.len() - *written {
                    return None;
                }

                let end = *written + length;
                if distance == 1 {
                    let byte = output[*written - 1];
                    output[*written..end].fill(byte);
                } else {
                    // Copy forward so the match can reuse bytes it just produced.
                    for dest in *written..end {
                        let byte = output[dest - distance];
                        output[dest] = byte;
                    }
                }
                *written = end;
            }
            _ => return None,
        }
    }
}

fn decode(input: &[u8], output: &mut [MaybeUninit<u8>], wrapped: bool) -> Option<usize> {
    let input = if wrapped {
        if input.len() < 3 {
            return None;
        }
        let cmf = input[0];
        let flg = input[1];
        if u16::from_be_bytes([cmf, flg]) % 31 != 0 || flg & 32 != 0 || cmf & 15 != 8 {
            return None;
        }
        // stb decodes the blocks without validating the Adler-32 trailer.
        &input[2..]
    } else {
        input
    };

    let mut reader = BitReader::new(input);
    let mut written = 0usize;
    loop {
        let is_final = reader.receive(1) != 0;
        match reader.receive(2) {
            0 => {
                let payload = reader.stored_payload()?;
                let end = written.checked_add(payload.len())?;
                let dest = output.get_mut(written..end)?;
                for (slot, &byte) in dest.iter_mut().zip(payload) {
                    slot.write(byte);
                }
                written = end;
            }
            1 => {
                let (literals, distances) = fixed_trees()?;
                compressed_block(&mut reader, output, &mut written, &literals, &distances)?;
            }
            2 => {
                let (literals, distances) = dynamic_trees(&mut reader)?;
                compressed_block(&mut reader, output, &mut written, &literals, &distances)?;
            }
            _ => return None,
        }
        if is_final {
            return Some(written);
        }
    }
}

unsafe fn decode_buffer(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
    wrapped: bool,
) -> c_int {
    if olen < 0 || ilen < 0 || (olen > 0 && obuffer.is_null()) || (ilen > 0 && ibuffer.is_null()) {
        return -1;
    }

    let input = if ilen == 0 {
        &[]
    } else {
        // SAFETY: The caller supplies an initialized, readable input region.
        unsafe { slice::from_raw_parts(ibuffer.cast::<u8>(), ilen as usize) }
    };
    let output = if olen == 0 {
        &mut []
    } else {
        // SAFETY: The caller supplies an exclusive, writable output region.
        unsafe { slice::from_raw_parts_mut(obuffer.cast::<MaybeUninit<u8>>(), olen as usize) }
    };

    decode(input, output, wrapped).map_or(-1, |written| written as c_int)
}

/// Decodes zlib-wrapped DEFLATE into a fixed buffer. Returns bytes written or -1.
///
/// # Safety
/// For positive lengths, `ibuffer` must point to `ilen` initialized, readable
/// bytes and `obuffer` must point to `olen` exclusively writable bytes. The
/// regions must not overlap and must remain valid for the duration of the call.
/// A pointer may be null when its length is zero.
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_buffer(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
) -> c_int {
    unsafe { decode_buffer(obuffer, olen, ibuffer, ilen, true) }
}

/// Decodes raw DEFLATE into a fixed buffer. Returns bytes written or -1.
///
/// # Safety
/// For positive lengths, `ibuffer` must point to `ilen` initialized, readable
/// bytes and `obuffer` must point to `olen` exclusively writable bytes. The
/// regions must not overlap and must remain valid for the duration of the call.
/// A pointer may be null when its length is zero.
#[no_mangle]
pub unsafe extern "C" fn stbi_zlib_decode_noheader_buffer(
    obuffer: *mut c_char,
    olen: c_int,
    ibuffer: *const c_char,
    ilen: c_int,
) -> c_int {
    unsafe { decode_buffer(obuffer, olen, ibuffer, ilen, false) }
}
