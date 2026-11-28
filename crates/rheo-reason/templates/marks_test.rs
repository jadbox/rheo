#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_wins() {
        let mut board = [' '; 9];
        assert!(place(&mut board, 0, 'X'));
        assert!(place(&mut board, 1, 'X'));
        assert!(place(&mut board, 2, 'X'));
        assert_eq!(winner(&board), Some('X'));
        assert!(has_winner(&board));
        // A full board with no line is a draw; a fresh one is not.
        let drawn = ['X', 'O', 'X', 'X', 'O', 'O', 'O', 'X', 'X'];
        assert!(is_draw(&drawn));
        assert!(!is_draw(&board));
        // A taken cell refuses, and the turn alternates.
        assert!(!place(&mut board, 2, 'O'));
        assert_eq!(turn('X'), 'O');
        assert!(render(&board).starts_with("X X X"));
    }
}
