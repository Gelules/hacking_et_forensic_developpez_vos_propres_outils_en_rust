use suppaftp::FtpStream;
use std::io::Read;

fn main() {
    let mut ftp = FtpStream::connect("ftp.gnu.org:21").unwrap();
    ftp.login("anonymous", "").unwrap();
    let mut reader = ftp.retr_as_buffer("welcome.msg").unwrap();
    let mut content = String::new();
    reader.read_to_string(&mut content).unwrap();
    println!("{content}");
    ftp.quit().unwrap();
}
