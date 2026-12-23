use suppaftp::FtpStream;

fn main() {
    let mut ftp = FtpStream::connect("ftp.gnu.org:21").expect("Connexion impossible");
    ftp.login("anonymous", "").expect("Login impossible");
    println!("Connecté au serveur FTP");
    println!("Répertoire courant: {}", ftp.pwd().unwrap());
    ftp.quit().unwrap();
}
