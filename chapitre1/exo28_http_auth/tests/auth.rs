use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// Serveur dont /depart redirige vers /prive, réservé à « jo » / « s:é ». Rend son adresse et,
/// pour chaque requête, le chemin et l'en-tête Authorization reçus. Répond en latin-1.
fn serve(challenge: &'static str) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (sender, requests) = channel();
    std::thread::spawn(move || {
        for client in listener.incoming() {
            let mut client = client.unwrap();
            let head: Vec<String> =
                BufReader::new(&client).lines().map(Result::unwrap).take_while(|line| !line.is_empty()).collect();
            let path = head[0].split(' ').nth(1).unwrap();
            let auth = head.iter().find_map(|line| line.strip_prefix("authorization: ")).unwrap_or("-");
            sender.send(format!("{path} {auth}")).unwrap();
            let reply = match (path, auth) {
                ("/depart", _) => "302 Found\r\nLocation: /prive".into(),
                (_, "Basic am86czrDqQ==") => "200 OK\r\nX-Essai: déjà \"42\"".into(),
                _ => format!("401 Unauthorized\r\nWWW-Authenticate: {challenge}"),
            };
            let reply = format!("HTTP/1.1 {reply}\r\nContent-Length: 3\r\nConnection: close\r\n\r\nété");
            client.write_all(&reply.chars().map(|c| c as u8).collect::<Vec<u8>>()).unwrap();
        }
    });
    (address, requests)
}

fn run(url: String, input: &str) -> Output {
    let mut tool = Command::new(env!("CARGO_BIN_EXE_exo28_http_auth"))
        .arg(url)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    tool.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    tool.wait_with_output().unwrap()
}

#[test]
fn demande_les_identifiants_puis_affiche_l_url_et_les_en_tetes() {
    let (address, requests) = serve("Negotiate, Basic realm=\"Coffre\"");
    let out = run(format!("{address}/depart"), "jo\nfaux\njo\ns:é\n");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(stderr.contains("realm=\"Coffre\""), "{stderr}");
    let lines: Vec<&[u8]> = out.stdout.split(|&byte| byte == b'\n').collect();
    assert!(lines.contains(&format!("URL finale: {address}/prive").as_bytes()));
    assert!(lines.contains(&&b"x-essai = d\xe9j\xe0 \"42\""[..]));
    assert!(lines.contains(&&b"\xe9t\xe9"[..]));
    assert_eq!(
        requests.try_iter().collect::<Vec<_>>(),
        ["/depart -", "/prive -", "/prive Basic am86ZmF1eA==", "/prive Basic am86czrDqQ=="]
    );
}

#[test]
fn n_envoie_pas_les_identifiants_a_un_serveur_qui_exige_digest() {
    let (address, requests) = serve("Digest realm=\"Coffre\"");
    let out = run(format!("{address}/prive"), "jo\ns:é\n");
    assert!(!out.status.success());
    assert_eq!(requests.try_iter().collect::<Vec<_>>(), ["/prive -"]);
}

#[test]
fn signale_une_saisie_interrompue() {
    let (address, _requests) = serve("Basic realm=\"Coffre\"");
    let out = run(format!("{address}/prive"), "jo\n");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("saisie interrompue"));
}
