use suppaftp::FtpStream;
use std::io::Read;

fn main() {
    let mut ftp = FtpStream::connect("ftp.gnu.org:21").unwrap();
    ftp.login("anonymous", "").unwrap();
    ftp.transfer_type(suppaftp::types::FileType::Binary).unwrap();
    let mut reader = ftp.retr_as_buffer("welcome.msg").unwrap();
    let mut data = Vec::new();
    reader.read_to_end(&mut data).unwrap();
    std::fs::write("download.txt", &data).unwrap();
    println!("Fichier téléchargé ({} octets)", data.len());
    ftp.quit().unwrap();
}
