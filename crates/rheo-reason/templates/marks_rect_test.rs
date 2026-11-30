#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_wins() {
        let mut board = [' '; {cells}];
        for i in 0..{run} {
            assert!(place(&mut board, i, 'X'));
        }
        assert_eq!(winner(&board), Some('X'));
        assert!(has_winner(&board));
        assert!(!is_draw(&board));
        assert!(!place(&mut board, 0, 'O'));
        assert_eq!(turn('X'), 'O');
        assert!(render(&board).starts_with("X X"));
    }
}
