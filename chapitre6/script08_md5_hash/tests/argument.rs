#![cfg(unix)]
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;

#[test]
fn octets_non_utf8_pris_tels_quels() {
    // « café » en latin-1 ; empreinte donnée par printf 'caf\351' | md5sum
    let sortie = Command::new(env!("CARGO_BIN_EXE_script08_md5_hash")).arg(OsStr::from_bytes(b"caf\xe9")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&sortie.stdout), "961f50f6282239d09e48f812c1ca7276\n");
}
