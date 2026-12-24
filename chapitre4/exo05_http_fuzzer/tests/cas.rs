use exo05_http_fuzzer::Primitive::*;
use exo05_http_fuzzer::{requetes_http, Requete};

/// Nombre de cas, et adler32 des 100 premiers octets, des 100 derniers et de la longueur de chacun.
fn signature(requete: &Requete) -> (usize, u32) {
    let (mut nombre, mut a, mut b) = (0, 1, 0);
    for cas in requete.cas() {
        let octets = cas.octets();
        let (debut, fin) = (&octets[..octets.len().min(100)], &octets[octets.len().saturating_sub(100)..]);
        for octet in [debut, fin, octets.len().to_string().as_bytes()].concat() {
            a = (a + u32::from(octet)) % 65521;
            b = (b + a) % 65521;
        }
        nombre += 1;
    }
    (nombre, b << 16 | a)
}

/// Les valeurs attendues viennent du vrai Sulley, lancé sur les requêtes du livre.
#[test]
fn memes_cas_que_sulley_dans_le_meme_ordre() {
    let http = [(36248, 0x0d558e4a), (9062, 0x97c7b2dc), (2292, 0xfc22b0af), (8787, 0xeb006728), (2207, 0x14164f1e)];
    assert_eq!(requetes_http().each_ref().map(signature), http);

    let ftp = |verbe, argument| {
        let corps = vec![Statique(verbe), Delimiteur(b" "), argument, Statique(b"\r\n")];
        signature(&Requete { nom: "", verbes: &[], corps })
    };
    assert_eq!(ftp(b"USER", Statique(b"ftp")), (47, 0xae38cf01));
    assert_eq!(ftp(b"STOR", Chaine(b"AAAA")), (1123, 0xc2981613));
}

#[test]
fn requete_valide_sans_rien_de_modifie() {
    let [verbes, _, post, _, cookie] = requetes_http();
    assert_eq!(verbes.valide(), b"GET /index.html HTTP/1.1\r\n\r\n");
    assert_eq!(cookie.valide(), b"GET / HTTP/1.1\r\nCookie: auth=1234567890\r\n\r\n");
    let attendu = format!(
        "POST / HTTP/1.1\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: 201\r\n\r\n{}={}",
        "A".repeat(100),
        "B".repeat(100)
    );
    assert_eq!(String::from_utf8(post.valide()).unwrap(), attendu);
}
