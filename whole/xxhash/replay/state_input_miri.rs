// Use the raw handle returned to a C caller and derive the input from that handle.
#[allow(dead_code)]
mod provider;
use provider::*;

macro_rules! check_state {
    ($create:ident, $reset:ident, $update:ident, $digest:ident, $free:ident,
     $stripe:expr, $buffer:expr, $expected:expr, $alias:expr) => {{
        let state = $create();
        assert!(!state.is_null());
        let raw = state.cast::<u8>();
        assert_eq!($reset(state, 7), 0);
        assert_eq!($update(state, [b'Q'; $stripe - 1].as_ptr().cast(), $stripe - 1), 0);
        // The first copy changes the last buffer byte to Q. C then clears
        // bufferedSize before reading those two bytes for the second copy.
        let control = [b'Q', b'Q', 0];
        let input = if $alias { raw.add($buffer + $stripe - 2).cast_const() } else { control.as_ptr() };
        assert_eq!($update(state, input.cast(), 3), 0);
        assert_eq!($digest(state), $expected);
        assert_eq!($free(state), 0);
    }};
}

fn main() {
    for alias in [false, true] {
        if alias { eprintln!("xxhash: disjoint control returned; starting overlapping call"); }
        unsafe {
            check_state!(XXH32_createState, XXH32_reset, XXH32_update, XXH32_digest, XXH32_freeState,
                         16, 24, 2135165118u32, alias);
            check_state!(XXH64_createState, XXH64_reset, XXH64_update, XXH64_digest, XXH64_freeState,
                         32, 40, 1029033840064074658u64, alias);
        }
    }
    eprintln!("xxhash: classic state-backed updates and digests verified");
}
