use suppaftp::FtpStream;

fn main() {
    let mut ftp = FtpStream::connect("ftp.gnu.org:21").unwrap();
    ftp.login("anonymous", "").unwrap();
    let list = ftp.nlst(None).unwrap();
    for entry in &list {
        println!("{entry}");
    }
    ftp.quit().unwrap();
}
