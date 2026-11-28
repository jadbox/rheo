fn main() {
    let mut board = [' '; 42];
    let mut mark = 'X';
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let Ok(column) = line.trim().parse::<usize>() else {
            continue;
        };
        if drop(&mut board, column, mark).is_none() {
            continue;
        }
        if let Some(won) = winner(&board) {
            println!("{won} wins");
            println!("{}", render(&board));
            return;
        }
        mark = turn(mark);
    }
    print!("{}", render(&board));
}
