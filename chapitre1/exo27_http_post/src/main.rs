fn main() {
    let client = reqwest::blocking::Client::new();
    let params = [("q", "test"), ("submit", "Search")];
    let resp = client.post("https://httpbin.org/post").form(&params).send().unwrap();
    let body = resp.text().unwrap();
    println!("{body}");
}
