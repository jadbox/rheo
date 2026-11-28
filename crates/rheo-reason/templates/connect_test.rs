#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_of_four_wins() {
        let mut board = [' '; 42];
        // X takes column 0 four times; O fills column 1 in between.
        assert_eq!(drop(&mut board, 0, 'X'), Some(35));
        assert_eq!(drop(&mut board, 1, 'O'), Some(36));
        assert_eq!(drop(&mut board, 0, 'X'), Some(28));
        assert_eq!(drop(&mut board, 1, 'O'), Some(29));
        assert_eq!(drop(&mut board, 0, 'X'), Some(21));
        assert_eq!(drop(&mut board, 1, 'O'), Some(22));
        assert_eq!(drop(&mut board, 0, 'X'), Some(14));
        assert_eq!(winner(&board), Some('X'));
        assert!(has_winner(&board));
        assert!(!is_draw(&board));
        assert_eq!(turn('X'), 'O');
        // A full column refuses, and gravity fills from the bottom.
        assert!(drop(&mut board, 0, 'O').is_some());
        assert!(drop(&mut board, 0, 'X').is_some());
        assert_eq!(drop(&mut board, 0, 'O'), None);
        assert!(!render(&board).is_empty());
    }
}
