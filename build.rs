use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

fn main() {
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let dest_path = Path::new(&out_dir).join("word_freq.rs");

    let data_path = Path::new("data/en_word_freq.txt");
    println!("cargo:rerun-if-changed=data/en_word_freq.txt");

    let file = fs::File::open(data_path)
        .expect("Cannot open data/en_word_freq.txt – run `make data` first");

    let reader = BufReader::new(file);

    let mut map = phf_codegen::Map::new();

    // Collect all lines first so we own the strings
    let all_lines: Vec<String> = reader
        .lines()
        .map(|l| l.expect("UTF-8 error in word freq file"))
        .collect();

    for line in &all_lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, '\t');
        let word = match parts.next() {
            Some(w) => w.trim(),
            None => continue,
        };
        let rank_str = match parts.next() {
            Some(r) => r.trim(),
            None => continue,
        };
        let rank: u32 = match rank_str.parse() {
            Ok(r) => r,
            Err(_) => continue,
        };
        if word.is_empty() {
            continue;
        }
        map.entry(word, &rank.to_string());
    }

    let mut out = fs::File::create(&dest_path).expect("Cannot create word_freq.rs");
    writeln!(
        out,
        "static WORD_FREQ: phf::Map<&'static str, u32> = {};",
        map.build()
    )
    .expect("Write failed");
}
