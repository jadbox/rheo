use std::collections::HashMap;
use std::io::BufRead;

fn main() {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        for word in line.split_whitespace() {
            *counts.entry(word.to_string()).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    // Most frequent first; ties in word order, so the output is total.
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (word, count) in ranked.into_iter().take({limit}) {
        println!("{count}\t{word}");
    }
}
