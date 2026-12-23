use std::env;
use walkdir::WalkDir;

fn main() {
    let dir = env::args().nth(1).unwrap_or_else(|| ".".into());
    let patterns: Vec<String> = env::args().skip(2).collect();
    let patterns: Vec<&str> = if patterns.is_empty() {
        vec!["*.py", "*.htm", "*.html"]
    } else {
        patterns.iter().map(|s| s.as_str()).collect()
    };
    for entry in WalkDir::new(&dir).into_iter().flatten() {
        let path = entry.path();
        if path.is_file() {
            let name = path.file_name().unwrap_or_default().to_str().unwrap_or("");
            for pattern in &patterns {
                if glob::Pattern::new(pattern).map_or(false, |p| p.matches(name)) {
                    println!("{}", path.display());
                    break;
                }
            }
        }
    }
}
