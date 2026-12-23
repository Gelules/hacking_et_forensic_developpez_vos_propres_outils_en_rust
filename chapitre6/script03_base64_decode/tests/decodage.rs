use std::io::Write;
use std::process::{Command, Output, Stdio};

const INVITE: &[u8] = b"Entrez le message en base 64: ";

fn decode(saisie: &[u8]) -> Output {
    let mut outil = Command::new(env!("CARGO_BIN_EXE_script03_base64_decode"))
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    outil.stdin.take().unwrap().write_all(saisie).unwrap();
    outil.wait_with_output().unwrap()
}

#[test]
fn octets_decodes_rendus_tels_quels() {
    // 6XTp est « été » en latin-1
    assert_eq!(decode(b"6XTp\n").stdout, [INVITE, b"Message original: \xe9t\xe9\n"].concat());
}

#[test]
fn caracteres_hors_alphabet_ignores() {
    for saisie in [&b"TG9 yZW0=\n"[..], b"\"TG9yZW0=\".\r\n", b"\xe9TG9-yZW0=\n"] {
        let sortie = decode(saisie);
        assert_eq!(sortie.stdout, [INVITE, b"Message original: Lorem\n"].concat(), "{}", saisie.escape_ascii());
        assert!(sortie.status.success());
    }
}

#[test]
fn bits_de_bourrage_non_nuls_acceptes() {
    // Un encodeur écrirait 9rI= : le L final porte deux bits de plus, où la stéganographie cache des données.
    assert_eq!(decode(b"9rL=\n").stdout, [INVITE, b"Message original: \xf6\xb2\n"].concat());
}

#[test]
fn base64_tronque_signale() {
    let sortie = decode(b"TG9yZW\n");
    assert_eq!(sortie.stdout, INVITE);
    assert!(!sortie.stderr.is_empty() && !sortie.status.success());
}
