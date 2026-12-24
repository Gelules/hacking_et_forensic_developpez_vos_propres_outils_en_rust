#![cfg(unix)]
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::process::Command;

fn decrypte(arguments: &[&[u8]]) -> Vec<u8> {
    let arguments = arguments.iter().map(|a| OsStr::from_bytes(a));
    Command::new(env!("CARGO_BIN_EXE_exo01_shift_decrypt")).args(arguments).output().unwrap().stdout
}

#[test]
fn phrase_du_livre() {
    let phrase = "livre sur la securite informatique et le ethical hacking : tout informaticien sensibilise au concept \
        de la securite informatique mais novice ou debutant dans le domaine de la securite des systemes d'informations. \
        Son adage est apprendre les attaques pour mieux se defendre.\n";
    assert_eq!(String::from_utf8_lossy(&decrypte(&[])), phrase);
}

#[test]
fn seules_les_minuscules_reculent_de_deux() {
    // Le dernier « é » est en latin-1.
    assert_eq!(decrypte(&[b"abcyz Sqp 2 \xe9"]), b"yzawx Son 2 \xe9\n");
}
