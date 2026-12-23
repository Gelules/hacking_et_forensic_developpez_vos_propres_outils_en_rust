#![cfg(unix)]
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;

fn rot13(argument: &[u8]) -> Vec<u8> {
    Command::new(env!("CARGO_BIN_EXE_script02_rot13_encode")).arg(OsStr::from_bytes(argument)).output().unwrap().stdout
}

#[test]
fn octets_non_utf8_conserves() {
    // « Été » en latin-1 : seule la lettre t change
    assert_eq!(rot13(b"\xc9t\xe9 AZaz"), b"\xc9g\xe9 NMnm\n");
    assert_eq!(rot13(b"\xc9g\xe9 NMnm"), b"\xc9t\xe9 AZaz\n");
}
