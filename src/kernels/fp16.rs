pub fn fp16_to_fp32_bits(h: u16) -> u32 {
    let w = (h as u32) << 16;
    let sign = w & 0x8000_0000;
    let nonsign = w & 0x7fff_ffff;

    if nonsign == 0 {
        return sign;
    }

    let renorm_shift = nonsign.leading_zeros().saturating_sub(5);
    let inf_nan_mask =
        (((nonsign + 0x0400_0000) as i32 >> 8) as u32) & 0x7f80_0000;
    let magnitude = ((nonsign << renorm_shift) >> 3) + ((0x70 - renorm_shift) << 23);

    sign | magnitude | inf_nan_mask
}
