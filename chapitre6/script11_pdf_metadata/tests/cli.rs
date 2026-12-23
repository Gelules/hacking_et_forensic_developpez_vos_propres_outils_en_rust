#![cfg(unix)]

use lopdf::{Document, EncryptionState, EncryptionVersion, Object, Permissions};
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::thread;

const ENI: &[u8] = b"<</Author(Editions ENI)>>";

/// PDF minimal. Objets : catalogue (1), arbre des pages (2), `objects` à partir de 3, puis les
/// pages. L'objet 3 est le dictionnaire Info, qui contient l'auteur.
fn pdf(pages: usize, objects: &[&[u8]]) -> Vec<u8> {
    let first_page = 3 + objects.len();
    let kids: String = (first_page..first_page + pages).map(|n| format!("{n} 0 R ")).collect();
    let mut all = vec![
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        format!("<</Type/Pages/Count {pages}/Kids[{kids}]>>").into_bytes(),
    ];
    all.extend(objects.iter().map(|object| object.to_vec()));
    all.extend(vec![b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 9 9]>>".to_vec(); pages]);

    let size = all.len() + 1;
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n");
    for (i, object) in all.iter().enumerate() {
        xref += &format!("{:010} 00000 n \n", out.len());
        out.extend([format!("{} 0 obj\n", i + 1).as_bytes(), object, b"\nendobj\n"].concat());
    }
    xref += &format!("trailer\n<</Size {size}/Root 1 0 R/Info 3 0 R>>\nstartxref\n{}\n%%EOF\n", out.len());
    out.extend(xref.into_bytes());
    out
}

/// Le même PDF chiffré. Un mot de passe vide limite les droits, mais n'empêche pas l'ouverture.
fn encrypted(pdf: &[u8], user_password: &str) -> Vec<u8> {
    let mut doc = Document::load_mem(pdf).unwrap();
    doc.trailer.set("ID", vec![Object::string_literal("id"), Object::string_literal("id")]);
    let state = EncryptionState::try_from(EncryptionVersion::V2 {
        document: &doc,
        owner_password: "proprietaire",
        user_password,
        key_length: 128,
        permissions: Permissions::PRINTABLE,
    });
    doc.encrypt(&state.unwrap()).unwrap();
    let mut out = Vec::new();
    doc.save_to(&mut out).unwrap();
    assert!(!out.windows(3).any(|w| w == b"ENI"), "l'auteur doit être chiffré");
    out
}

/// Analyse un dossier qui contient `files`, dont `tube.pdf` est un tube nommé. Rend les lignes
/// affichées, triées, les messages d'erreur et le code de sortie.
fn scan(test: &str, files: &[(&str, Vec<u8>)]) -> (Vec<String>, String, Option<i32>) {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("script11_{test}"));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join(OsStr::from_bytes(b"\xe9t\xe9"));
    fs::create_dir_all(&dir).unwrap();
    for (name, content) in files {
        let (file, content) = (dir.join(name), content.clone());
        if *name == "tube.pdf" {
            // Un écrivain attend au bout du tube : un outil qui le lirait y trouverait le PDF.
            assert!(Command::new("mkfifo").arg(&file).status().unwrap().success());
            thread::spawn(move || fs::write(file, content));
        } else {
            fs::write(file, content).unwrap();
        }
    }
    let out = Command::new(env!("CARGO_BIN_EXE_script11_pdf_metadata"))
        .arg(&dir)
        .output()
        .unwrap();
    fs::remove_dir_all(root).unwrap();
    let prefix = format!("Matched:{}/", dir.display());
    let stdout = String::from_utf8_lossy(&out.stdout).replace(&prefix, "");
    let mut lines: Vec<_> = stdout.lines().map(String::from).collect();
    lines.sort();
    (lines, String::from_utf8_lossy(&out.stderr).into_owned(), out.status.code())
}

#[test]
fn trouve_l_auteur_sous_toutes_ses_formes() {
    let (lines, stderr, code) = scan(
        "auteurs",
        &[
            ("ascii.pdf", pdf(6, &[ENI])),
            ("utf16.pdf", pdf(6, &[b"<</Author<FEFF00C900640020 0045004E0049>>>"])),
            ("objet_a_part.pdf.bak", pdf(7, &[b"<</Author 4 0 R>>", b"(Eni)"])),
            ("droits_limites.pdf", encrypted(&pdf(6, &[ENI]), "")),
            ("cinq_pages.pdf", pdf(5, &[ENI])),
            ("autre_auteur.pdf", pdf(6, &[b"<</Author(Dupont)>>"])),
            ("sans_auteur.pdf", pdf(6, &[b"<<>>"])),
            ("sans_info.pdf", String::from_utf8(pdf(6, &[ENI])).unwrap().replace("/Info 3 0 R", "").into()),
        ],
    );
    assert_eq!(
        lines,
        ["ascii.pdf-6 pages", "droits_limites.pdf-6 pages", "objet_a_part.pdf.bak-7 pages", "utf16.pdf-6 pages"]
    );
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
}

#[test]
fn signale_les_pdf_non_verifies_et_continue() {
    let nested = [b"<</Author(Editions ENI)/X".to_vec(), b"[".repeat(10_000), b"]".repeat(10_000), b">>".to_vec()];
    let whole = pdf(6, &[ENI]);
    let four_pages = String::from_utf8(pdf(4, &[ENI])).unwrap();
    let bad = [
        ("piege.pdf", pdf(6, &[&nested.concat()])),
        ("neuf_pages_dont_quatre_lisibles.pdf", four_pages.replace("/Count 4", "/Count 9").into()),
        ("mot_de_passe.pdf", encrypted(&whole, "secret")),
        ("coupe.pdf", whole[..whole.len() / 2].to_vec()),
        ("texte.pdf", b"pas un PDF".to_vec()),
        ("tube.pdf", whole.clone()),
    ];
    let (lines, stderr, code) = scan("defauts", &[&bad[..], &[("entier.pdf", whole)]].concat());
    assert_eq!(lines, ["entier.pdf-6 pages"], "{stderr}");
    for (name, _) in &bad {
        assert!(stderr.contains(name), "{name} : {stderr}");
    }
    assert_eq!(code, Some(1));
}

#[test]
fn signale_un_dossier_absent() {
    let out = Command::new(env!("CARGO_BIN_EXE_script11_pdf_metadata"))
        .arg("/dossier/absent")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("/dossier/absent"), "{out:?}");
    assert_eq!(out.status.code(), Some(1));
}
