fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("Usage: {} <url> <user> <password>", args[0]);
        std::process::exit(1);
    }
    let client = reqwest::blocking::Client::new();
    let resp = client.get(&args[1]).basic_auth(&args[2], Some(&args[3])).send().unwrap();
    println!("Status: {}", resp.status());
    println!("{}", resp.text().unwrap());
}
