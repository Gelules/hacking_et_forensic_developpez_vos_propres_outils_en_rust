//! Fuzzing par blocs, partagé avec exo06 : une requête est une suite de primitives, et chaque cas en
//! remplace une seule par une valeur de sa bibliothèque. Les valeurs et leur ordre sont ceux de Sulley
//! (<https://github.com/OpenRCE/sulley>, GPL), pour que les cas portent les mêmes numéros.

use std::fmt;
use std::io::{self, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::thread;
use std::time::{Duration, Instant};

/// Motifs, chacun avec son nombre de répétitions : une valeur peut faire 1 Mo, elle n'est construite qu'à l'envoi.
type Valeur = Vec<(Vec<u8>, usize)>;
type Motif = (&'static [u8], usize);

pub enum Primitive<'a> {
    /// La même dans tous les cas.
    Statique(&'a [u8]),
    Delimiteur(&'a [u8]),
    Chaine(&'a [u8]),
    /// Longueur, en décimal, de la dernière primitive de la requête.
    Taille,
    /// Rien, puis ce bloc répété de 0 fois au maximum donné, selon le pas donné.
    Repetition(&'a [u8], usize, usize),
}
use Primitive::*;

pub struct Requete<'a> {
    pub nom: &'a str,
    /// Débuts possibles de la requête, tous essayés avec chaque valeur ; vide si elle n'en a pas.
    pub verbes: &'a [&'a str],
    pub corps: Vec<Primitive<'a>>,
}

pub struct Cas<'a> {
    requete: &'a Requete<'a>,
    verbe: &'a str,
    /// Rang de la primitive remplacée et sa valeur ; aucune quand la requête est valide.
    mutation: Option<(usize, Valeur)>,
}

fn repete(motif: &[u8], fois: usize) -> Valeur {
    vec![(motif.to_vec(), fois)]
}

fn delimiteurs(defaut: &[u8]) -> Vec<Valeur> {
    /// Des caractères seuls, puis des motifs répétés.
    const COURANTS: [(&[u8], &[Motif]); 3] = [
        (b" \t", &[(b"\t ", 100), (b"\t\r\n", 100)]),
        (b"!@#$%^&*()-_+=:", &[(b": ", 100), (b":7", 100)]),
        (b";'\"/\\?<>.,\r\n", &[(b"\r\n", 64), (b"\r\n", 128), (b"\r\n", 512)]),
    ];
    let mut valeurs = [2, 5, 10, 25, 100, 500, 1000].map(|n| repete(defaut, n)).to_vec();
    valeurs.push(repete(b"", 1));
    if defaut == b" " { valeurs.extend([1, 2, 100].map(|n| repete(b"\t", n))); }
    for (seuls, repetes) in COURANTS {
        valeurs.extend(seuls.iter().map(|c| repete(&[*c], 1)));
        valeurs.extend(repetes.iter().map(|(motif, n)| repete(motif, *n)));
    }
    valeurs
}

fn chaines(defaut: &[u8]) -> Vec<Valeur> {
    const FIXES: [Motif; 40] = [
        (b"/.../.../.../.../.../.../.../.../.../.../", 1),
        (b"/../../../../../../../../../../../../etc/passwd", 1),
        (b"/../../../../../../../../../../../../boot.ini", 1),
        (b"..:..:..:..:..:..:..:..:..:..:..:..:..:", 1),
        (b"\\\\*", 1),
        (b"\\\\?\\", 1),
        (b"/\\", 5000),
        (b"/.", 5000),
        (b"!@#$%%^#$%#$@#$%$$@#$%^^**(()", 1),
        (b"%01%02%03%04%0a%0d%0aADSF", 1),
        (b"%01%02%03@%04%0a%0d%0aADSF", 1),
        (b"/%00/", 1),
        (b"%00/", 1),
        (b"%00", 1),
        (b"%u0000", 1),
        (b"%\xfe\xf0%\x00\xff", 1),
        (b"%\xfe\xf0%\x01\xff", 20),
        (b"%n", 100),
        (b"%n", 500),
        (b"\"%n\"", 500),
        (b"%s", 100),
        (b"%s", 500),
        (b"\"%s\"", 500),
        (b"|touch /tmp/SULLEY", 1),
        (b";touch /tmp/SULLEY;", 1),
        (b"|notepad", 1),
        (b";notepad;", 1),
        (b"\nnotepad\n", 1),
        (b"1;SELECT%20*", 1),
        (b"'sqlattempt1", 1),
        (b"(sqlattempt2)", 1),
        (b"OR%201=1", 1),
        (b"\xde\xad\xbe\xef", 1),
        (b"\xde\xad\xbe\xef", 10),
        (b"\xde\xad\xbe\xef", 100),
        (b"\xde\xad\xbe\xef", 1000),
        (b"\xde\xad\xbe\xef", 10_000),
        (b"\x00", 1000),
        (b"\r\n", 100),
        (b"<>", 500),
    ];
    const MOTIFS: [&[u8]; 30] = [
        b"A", b"B", b"1", b"2", b"3", b"<", b">", b"'", b"\"", b"/", b"\\", b"?", b"=", b"a=", b"&", b".", b",", b"(", b")",
        b"]", b"[", b"%", b"*", b"-", b"+", b"{", b"}", b"\x14", b"\xfe", b"\xff",
    ];
    // Autour des tailles de tampon habituelles.
    const LONGUEURS: [usize; 34] = [
        128, 255, 256, 257, 511, 512, 513, 1023, 1024, 2048, 2049, 4095, 4096, 4097, 5000, 10_000, 20_000, 32_762, 32_763,
        32_764, 32_765, 32_766, 32_767, 32_768, 32_769, 65_533, 65_534, 65_535, 65_536, 65_537, 99_999, 100_000, 500_000,
        1_000_000,
    ];
    let chemin = |debut: &[u8]| vec![(debut.to_vec(), 1), (b"A".to_vec(), 5000), (b"\0".to_vec(), 2)];
    let mut valeurs = vec![repete(b"", 1), chemin(b"/.:/"), chemin(b"/.../")];
    valeurs.extend(FIXES.iter().map(|(motif, n)| repete(motif, *n)));
    valeurs.extend(MOTIFS.iter().flat_map(|motif| LONGUEURS.map(|n| repete(motif, n))));
    // Un octet nul au milieu.
    valeurs.extend([128, 256, 1024, 2048, 4096, 32_767, 65_535].map(|n| {
        vec![(b"B".to_vec(), n / 2), (b"\0".to_vec(), 1), (b"B".to_vec(), n - n / 2)]
    }));
    valeurs.extend([2, 10, 100].map(|n| repete(defaut, n)));
    valeurs.extend([2, 10, 100].map(|n| vec![(defaut.to_vec(), n), (b"\xfe".to_vec(), 1)]));
    valeurs
}

/// Entiers de 32 bits signés, autour des limites où un calcul de taille déborde.
fn tailles() -> Vec<Valeur> {
    let maximum = 1_i64 << 32;
    let limites = [0, maximum / 2, maximum / 3, maximum / 4, maximum / 8, maximum / 16, maximum / 32, maximum];
    let entiers = limites.into_iter().flat_map(|n| n - 10..n + 10).filter(|n| (0..maximum).contains(n));
    entiers.map(|n| repete((n as i32).to_string().as_bytes(), 1)).collect()
}

impl Primitive<'_> {
    fn mutations(&self) -> Vec<Valeur> {
        match self {
            Statique(_) => Vec::new(),
            Delimiteur(defaut) => delimiteurs(defaut),
            Chaine(defaut) => chaines(defaut),
            Taille => tailles(),
            Repetition(bloc, maximum, pas) => (0..=*maximum).step_by(*pas).map(|n| repete(bloc, n)).collect(),
        }
    }
}

impl<'a> Requete<'a> {
    /// D'abord chaque verbe seul, puis, pour chaque verbe, toutes les valeurs de chaque primitive.
    pub fn cas(&'a self) -> impl Iterator<Item = Cas<'a>> {
        let cas = move |verbe, mutation| Cas { requete: self, verbe, mutation };
        let verbes: &[&str] = if self.verbes.is_empty() { &[""] } else { self.verbes };
        self.verbes.iter().map(move |verbe| cas(verbe, None)).chain(verbes.iter().flat_map(move |verbe| {
            self.corps.iter().enumerate().flat_map(move |(rang, primitive)| {
                primitive.mutations().into_iter().map(move |valeur| cas(verbe, Some((rang, valeur))))
            })
        }))
    }

    /// La requête sans rien de modifié.
    pub fn valide(&self) -> Vec<u8> {
        Cas { requete: self, verbe: self.verbes.first().unwrap_or(&""), mutation: None }.octets()
    }
}

impl Cas<'_> {
    pub fn octets(&self) -> Vec<u8> {
        let dernier = self.requete.corps.len() - 1;
        let taille = self.primitive(dernier, 0).len();
        let mut octets = self.verbe.as_bytes().to_vec();
        for rang in 0..=dernier { octets.extend(self.primitive(rang, taille)); }
        octets
    }

    /// Octets de cette primitive, où `taille` est la longueur de la dernière.
    fn primitive(&self, rang: usize, taille: usize) -> Vec<u8> {
        match (&self.mutation, &self.requete.corps[rang]) {
            (Some((r, valeur)), _) if *r == rang => valeur.iter().map(|(motif, n)| motif.repeat(*n)).collect::<Vec<_>>().concat(),
            (_, Statique(defaut) | Delimiteur(defaut) | Chaine(defaut)) => defaut.to_vec(),
            (_, Taille) => taille.to_string().into_bytes(),
            (_, Repetition(..)) => Vec::new(),
        }
    }
}

/// Début d'une valeur ou d'une réponse, sans caractère de commande du terminal.
fn apercu(octets: &[u8]) -> String {
    let suite = if octets.len() > 60 { "…" } else { "" };
    format!("« {}{suite} »", octets[..octets.len().min(60)].escape_ascii())
}

impl fmt::Display for Cas<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if !self.verbe.is_empty() { write!(f, " {}", self.verbe)?; }
        let Some((rang, _)) = self.mutation else { return write!(f, " : requête valide") };
        let remplacee = match self.requete.corps[rang] {
            Statique(defaut) | Delimiteur(defaut) | Chaine(defaut) => apercu(defaut),
            Taille => "taille".into(),
            Repetition(..) => "répétition".into(),
        };
        let valeur = self.primitive(rang, 0);
        write!(f, " : {remplacee} devient {} ({} octet(s))", apercu(&valeur), valeur.len())
    }
}

/// « hôte » ou « hôte:port » ; une adresse IPv6 nue contient plusieurs « : ».
pub fn adresse(hote: &str, port: u16) -> String {
    let complete = hote.matches(':').count() == 1 || hote.contains("]:");
    if complete { hote.into() } else { format!("{hote}:{port}") }
}

/// Numéro du premier cas à envoyer, 1 par défaut.
pub fn premier_cas(argument: Option<&String>) -> Result<usize, String> {
    let texte = argument.map_or("1", String::as_str);
    texte.parse().ok().filter(|n| *n > 0).ok_or(format!("Premier cas invalide : {texte}"))
}

/// Attente la plus longue pour ouvrir une connexion, envoyer ou recevoir.
const DELAI: Duration = Duration::from_secs(5);

/// Essaie chaque adresse de cet hôte.
pub fn connecter(adresse: &str) -> io::Result<BufReader<TcpStream>> {
    let nommer = |e: io::Error| io::Error::new(e.kind(), format!("{adresse}: {e}"));
    let mut essai = Err(ErrorKind::AddrNotAvailable.into());
    for ip in adresse.to_socket_addrs().map_err(nommer)? {
        essai = TcpStream::connect_timeout(&ip, DELAI);
        if essai.is_ok() { break; }
    }
    let flux = essai.map_err(nommer)?;
    flux.set_read_timeout(Some(DELAI))?;
    flux.set_write_timeout(Some(DELAI))?;
    Ok(BufReader::new(flux))
}

/// Lit jusqu'à la fin de ligne où `complete` accepte la réponse. Si elle n'arrive pas, rend le début reçu :
/// un serveur qui se tait, ferme, envoie au compte-gouttes ou sans fin ne bloque pas l'appelant.
pub fn lire(flux: &mut BufReader<TcpStream>, complete: impl Fn(&[u8]) -> bool) -> io::Result<Vec<u8>> {
    let (debut, mut reponse) = (Instant::now(), Vec::new());
    while let Some(octet) = flux.by_ref().bytes().next() {
        match octet {
            Ok(octet) => reponse.push(octet),
            Err(_) if !reponse.is_empty() => break,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Err(io::Error::new(ErrorKind::TimedOut, "rien reçu en 5 s"));
            }
            Err(e) => return Err(e),
        }
        if reponse.ends_with(b"\n") && complete(&reponse) || reponse.len() == 100_000 { break; }
        // Hors délai, lire sans attendre ce qui est déjà arrivé : l'outil a pu être suspendu.
        if debut.elapsed() > DELAI { flux.get_ref().set_nonblocking(true)?; }
    }
    flux.get_ref().set_nonblocking(false)?;
    if reponse.is_empty() { return Err(io::Error::new(ErrorKind::UnexpectedEof, "connexion fermée par le serveur")); }
    Ok(reponse)
}

/// Envoie les cas de la dernière requête de chaque chemin, chacun dans sa session, à partir du cas `premier`.
///
/// `ouvrir` ouvre une session et y envoie les requêtes valides qui précèdent ; `complete` dit si les lignes
/// reçues font une réponse entière. Le serveur est tombé quand une requête valide reste sans réponse ou qu'une
/// session ne s'ouvre plus, sauf erreur `PermissionDenied` : il la refuse.
pub fn fuzzer(
    chemins: &[Vec<&Requete>],
    premier: usize,
    pause: Duration,
    ouvrir: impl Fn(&[&Requete]) -> io::Result<BufReader<TcpStream>>,
    complete: impl Fn(&[u8]) -> bool,
) -> Result<(), String> {
    let nom = |chemin: &[&Requete]| chemin.iter().map(|r| r.nom).collect::<Vec<_>>().join(" -> ");
    let nombres: Vec<_> = chemins.iter().map(|chemin| chemin[chemin.len() - 1].cas().count()).collect();
    let total: usize = nombres.iter().sum();
    if premier > total { return Err(format!("Premier cas invalide : {premier}, il n'y en a que {total}")); }
    println!("{total} cas :");
    for (chemin, nombre) in chemins.iter().zip(nombres) { println!("  {nombre} pour {}", nom(chemin)); }

    let ouvrir = |avant: &[&Requete]| {
        thread::sleep(pause);
        ouvrir(avant)
    };
    // Figé, ou mort derrière un relais, un serveur accepte encore les connexions : il doit répondre à une requête valide.
    let verifier = || {
        let mut flux = ouvrir(&[])?;
        flux.get_mut().write_all(&chemins[0][0].valide())?;
        lire(&mut flux, &complete)
    };

    let (mut numero, mut muets, mut dernier) = (0, 0, None);
    // Vrai au départ et après chaque cas sans réponse.
    let mut doute = true;
    for chemin in chemins {
        let (requete, avant) = chemin.split_last().unwrap();
        for cas in requete.cas() {
            numero += 1;
            if numero < premier { continue; }
            let vivant = if doute { verifier().map(drop) } else { Ok(()) };
            let mut flux = match vivant.and_then(|()| ouvrir(avant)) {
                Ok(flux) => flux,
                Err(e) => return arret(dernier, e).map(|()| println!("Une fois le serveur relancé, reprendre au cas {numero}.")),
            };
            // Un refus pendant l'envoi, comme « 414 URI Too Long », se lit dans la réponse.
            let _ = flux.get_mut().write_all(&cas.octets());
            let reponse = lire(&mut flux, &complete);
            doute = reponse.is_err();
            muets += usize::from(doute);
            let reponse = reponse.map_or_else(|e| format!("SANS RÉPONSE ({e})"), |octets| apercu(octets.trim_ascii_end()));
            let cas = format!("cas {numero}/{total}, {}{cas}", nom(chemin));
            println!("{cas} : {reponse}");
            dernier = Some(cas);
        }
    }
    // Le dernier cas a pu faire tomber le serveur, même après une réponse.
    if let Err(e) = verifier() { return arret(dernier, e); }
    println!("{} cas envoyés, dont {muets} sans réponse.", total + 1 - premier);
    Ok(())
}

/// Le serveur ne répond plus. Sans aucun cas envoyé, ou s'il refuse la session, c'est une erreur ; sinon une chute.
fn arret(dernier: Option<String>, erreur: io::Error) -> Result<(), String> {
    match dernier {
        None => Err(erreur.to_string()),
        Some(cas) if erreur.kind() == ErrorKind::PermissionDenied => Err(format!("{erreur} (après le {cas})")),
        Some(cas) => {
            println!("CRASH après le {cas} : le serveur ne répond plus ({erreur}).");
            println!("Ce cas l'a fait tomber, ou l'un des précédents si la chute a tardé.");
            Ok(())
        }
    }
}

/// Les cinq blocs du livre (p. 200-201).
pub fn requetes_http() -> [Requete<'static>; 5] {
    let verbes = |nom, verbes| Requete {
        nom,
        verbes,
        corps: vec![
            Delimiteur(b" "),
            Delimiteur(b"/"),
            Chaine(b"index.html"),
            Delimiteur(b" "),
            Chaine(b"HTTP"),
            Delimiteur(b"/"),
            Chaine(b"1"),
            Delimiteur(b"."),
            Chaine(b"1"),
            Statique(b"\r\n\r\n"),
        ],
    };
    let sans_verbe = |nom, corps| Requete { nom, verbes: &[], corps };
    [
        verbes("HTTP VERBS", &["GET", "HEAD", "POST", "OPTIONS", "TRACE", "PUT", "DELETE", "PROPFIND"]),
        verbes("HTTP VERBS BASIC", &["GET", "HEAD"]),
        sans_verbe("HTTP VERBS POST", vec![
            Statique(b"POST / HTTP/1.1\r\nContent-Type: "),
            Chaine(b"application/x-www-form-urlencoded"),
            Statique(b"\r\nContent-Length: "),
            Taille,
            Statique(b"\r\n\r\n"),
            Chaine(
                b"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\
                BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB",
            ),
        ]),
        sans_verbe("HTTP HEADERS", vec![
            Statique(b"GET / HTTP/1.1\r\n"),
            Chaine(b"Host"),
            Delimiteur(b":"),
            Delimiteur(b" "),
            Chaine(b"localhost"),
            Delimiteur(b"\r\n"),
            Statique(b"User-Agent: "),
            Chaine(b"Mozilla/5.0 (Windows; U)"),
            Statique(b"\r\nAccept-Language: "),
            Chaine(b"en-us"),
            Delimiteur(b","),
            Chaine(b"en;q=0.5"),
            Statique(b"\r\nKeep-Alive: "),
            Chaine(b"300"),
            Statique(b"\r\nConnection: "),
            Chaine(b"keep-alive"),
            Statique(b"\r\nReferer: "),
            Chaine(b"http://dvlabs.tippingpoint.com"),
            Statique(b"\r\n\r\n"),
        ]),
        sans_verbe("HTTP COOKIE", vec![
            Statique(b"GET / HTTP/1.1\r\nCookie: "),
            Chaine(b"auth"),
            Delimiteur(b"="),
            Chaine(b"1234567890"),
            Statique(b"\r\n"),
            Repetition(b"Cookie: auth=1234567890\r\n", 5000, 500),
            Statique(b"\r\n"),
        ]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;
    use std::net::TcpListener;

    #[test]
    fn port_par_defaut() {
        let adresses = ["hote", "hote:8080", "::1", "[::1]:8080"].map(|hote| adresse(hote, 80));
        assert_eq!(adresses, ["hote:80", "hote:8080", "::1:80", "[::1]:8080"]);
    }

    /// Lit la réponse d'un serveur qui envoie ce bloc sans s'arrêter ; il renonce après 60 blocs.
    fn lire_sans_fin(bloc: &'static [u8], pause: Duration) -> Vec<u8> {
        // « localhost » a souvent deux adresses : le serveur n'écoute que sur la première.
        let ecoute = TcpListener::bind("localhost:0").unwrap();
        let mut client = connecter(&format!("localhost:{}", ecoute.local_addr().unwrap().port())).unwrap();
        let (mut serveur, _) = ecoute.accept().unwrap();
        thread::spawn(move || {
            for _ in 0..60 {
                if serveur.write_all(bloc).is_err() { return; }
                thread::sleep(pause);
            }
        });
        let recue = lire(&mut client, |_| true).unwrap();
        // La lecture suivante attend de nouveau.
        client.fill_buf().unwrap();
        recue
    }

    #[test]
    fn reponse_sans_fin_coupee() {
        assert_eq!(lire_sans_fin(&[b'A'; 8192], Duration::ZERO).len(), 100_000);
        // Une ligne entière est rendue sans attendre la suite.
        assert_eq!(lire_sans_fin(b"A\n", Duration::from_secs(1)), b"A\n");
    }

    #[test]
    fn reponse_au_compte_gouttes_coupee() {
        // Chaque bloc arrive bien avant le délai de lecture ; en entier, la réponse prendrait 60 s.
        let recue = lire_sans_fin(&[b'A'; 9000], Duration::from_secs(1)).len();
        // Coupée après 5 s environ ; le dernier bloc arrivé, plus grand que le tampon, est rendu en entier.
        assert!((4..=8).any(|blocs| recue == blocs * 9000), "{recue}");
    }
}
