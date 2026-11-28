fn main() {
    let mut count = 0usize;
    for line in std::io::stdin().lines().map_while(Result::ok) {
        if {predicate} {
            count += 1;
        }
    }
    println!("{count}");
}
