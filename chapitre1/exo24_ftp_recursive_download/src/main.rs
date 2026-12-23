use std::fs;
use std::io::Read;
use suppaftp::FtpStream;

fn download_dir(ftp: &mut FtpStream, remote: &str, local: &str) {
    fs::create_dir_all(local).unwrap();
    let entries = ftp.nlst(Some(remote)).unwrap_or_default();
    for entry in entries {
        let name = entry.rsplit('/').next().unwrap_or(&entry);
        if name.is_empty() || name == "." || name == ".." { continue; }
        let remote_path = format!("{remote}/{name}");
        let local_path = format!("{local}/{name}");
        if ftp.cwd(&remote_path).is_ok() {
            ftp.cwd(remote).unwrap();
            download_dir(ftp, &remote_path, &local_path);
        } else if let Ok(mut reader) = ftp.retr_as_buffer(&remote_path) {
            let mut data = Vec::new();
            reader.read_to_end(&mut data).unwrap();
            fs::write(&local_path, &data).unwrap();
            println!("Téléchargé: {remote_path}");
        }
    }
}

fn main() {
    let server = std::env::args().nth(1).unwrap_or_else(|| "ftp.gnu.org".into());
    let dir = std::env::args().nth(2).unwrap_or_else(|| "/".into());
    let mut ftp = FtpStream::connect(format!("{server}:21")).unwrap();
    ftp.login("anonymous", "").unwrap();
    download_dir(&mut ftp, &dir, "ftp_download");
    ftp.quit().unwrap();
}
