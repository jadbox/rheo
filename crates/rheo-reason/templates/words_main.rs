fn main() {
    let mut count = 0usize;
    for line in std::io::stdin().lines().map_while(Result::ok) {
        count += line.split_whitespace().count();
    }
    println!("{count}");
}
