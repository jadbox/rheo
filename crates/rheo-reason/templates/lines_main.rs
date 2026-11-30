fn count_line(line: &str) -> usize {
    if {predicate} {
        1
    } else {
        0
    }
}

fn main() {
    let mut count = 0usize;
    let paths: Vec<String> = std::env::args().skip(1).collect();
    if paths.is_empty() {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            count += count_line(&line);
        }
    } else {
        for path in paths {
            let text = std::fs::read_to_string(&path).expect("read");
            for line in text.lines() {
                count += count_line(line);
            }
        }
    }
    println!("{count}");
}
