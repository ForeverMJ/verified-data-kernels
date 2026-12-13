#![forbid(unsafe_code)]
use std::error::Error;
use std::io::{self, BufReader, BufWriter, Read, Write};
use verified_data_kernels::{audio, codec, image, tensor, text};

const USAGE: &str = "data-kernels OP [ARGS]\nfilters on stdin: rgb-luma | rgba-on-white | alaw-pcm16 | fp16-fp32 | flac-crc8 | zstd-prefix\nscalar operations: lz4-bound SIZE | xxh32-final STATE | deflate-code CODE LENGTH | encode-codepoint CODE";

fn records<const N: usize, const M: usize>(
    mut input: impl Read,
    mut output: impl Write,
    convert: impl Fn([u8; N]) -> [u8; M],
) -> io::Result<()> {
    let mut buf = [0u8; 8192];
    let mut carry = 0;
    loop {
        let n = input.read(&mut buf[carry..])?;
        if n == 0 {
            if carry != 0 {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "partial input record",
                ));
            }
            return output.flush();
        }
        let available = n + carry;
        for item in buf[..available].chunks_exact(N) {
            output.write_all(&convert(item.try_into().unwrap()))?;
        }
        carry = available % N;
        buf.copy_within(available - carry..available, 0);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let names: Vec<_> = args.iter().map(String::as_str).collect();
    let mut input = BufReader::new(io::stdin().lock());
    let mut out = BufWriter::new(io::stdout().lock());
    match names.as_slice() {
        ["rgb-luma"] => records(input, &mut out, |[r, g, b]| [image::rgb8_luma(r, g, b)])?,
        ["rgba-on-white"] => records(input, &mut out, |[r, g, b, a]| {
            [r, g, b].map(|c| image::composite_channel(c, a, 255))
        })?,
        ["alaw-pcm16"] => records(input, &mut out, |[x]| audio::alaw_to_pcm16(x).to_le_bytes())?,
        ["fp16-fp32"] => records(input, &mut out, |b| {
            tensor::fp16_to_fp32_bits(u16::from_le_bytes(b)).to_le_bytes()
        })?,
        ["flac-crc8"] => {
            let mut crc = 0;
            let mut buf = [0u8; 8192];
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                crc = buf[..n].iter().copied().fold(crc, audio::flac_crc8_update);
            }
            writeln!(out, "{crc:02x}")?;
        }
        ["zstd-prefix"] => {
            let mut magic = [0; 4];
            input.read_exact(&mut magic)?;
            writeln!(out, "{}", codec::zstd_skippable_magic(magic))?;
        }
        ["lz4-bound", size] => writeln!(out, "{}", codec::lz4_compress_bound(size.parse()?))?,
        ["xxh32-final", state] => writeln!(out, "{:08x}", codec::xxh32_avalanche(state.parse()?))?,
        ["deflate-code", code, length] => {
            let value = codec::reverse_deflate_code(code.parse()?, length.parse()?)
                .ok_or("length must be 1..15")?;
            writeln!(out, "{value}")?;
        }
        ["encode-codepoint", code] => {
            let (bytes, len) = text::encode_codepoint(code.parse()?);
            if len == 0 {
                return Err("code point outside upstream encoding range".into());
            }
            out.write_all(&bytes[..len as usize])?;
        }
        ["--help"] => writeln!(out, "{USAGE}")?,
        _ => return Err(USAGE.into()),
    }
    out.flush()?;
    Ok(())
}
fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
