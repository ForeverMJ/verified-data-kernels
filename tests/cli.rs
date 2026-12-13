use std::io::Write;
use std::process::{Command, Output, Stdio};

fn cli(args: &[&str], input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_data-kernels"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}
#[test]
fn invalid_arguments_and_partial_records_fail() {
    for (args, bytes) in [
        (vec!["rgb-luma"], vec![1, 2]),
        (vec!["fp16-fp32"], vec![1]),
        (vec!["zstd-prefix"], vec![1, 2, 3]),
        (vec!["deflate-code", "1", "16"], vec![]),
        (vec!["encode-codepoint", "-1"], vec![]),
        (vec!["unknown"], vec![]),
    ] {
        assert!(!cli(&args, &bytes).status.success(), "{args:?}");
    }
}
#[test]
fn rgb_records_cross_input_buffer_boundaries() {
    let input = [255, 0, 0].repeat(3001);
    let out = cli(&["rgb-luma"], &input);
    assert!(out.status.success());
    assert_eq!(out.stdout, vec![76; 3001]);
}
