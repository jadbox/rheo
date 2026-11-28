#[cfg(test)]
mod contract {
    use super::*;

    fn empty_game() -> {state_ty} {
        {state_ty} {
            width: {width},
            height: {height},
            cells: vec![0; ({width} * {height}) as usize],
            px: 0,
            py: 0,
            kind: 0,
            rot: 0,
            seed: 1,
            score: 0,
            over: false,
        }
    }

    #[test]
    fn a_fresh_piece_fits_on_an_empty_board() {
        let mut game = empty_game();
        {spawn}(&mut game);
        assert!(fits(&game, game.kind, game.rot, game.px, game.py));
        assert!(!game.over);
    }

    #[test]
    fn gravity_stays_inside_the_board() {
        let mut game = empty_game();
        {spawn}(&mut game);
        for _ in 0..{height} + 2 {
            {step}(&mut game);
        }
        assert!(game.py < {height});
    }

    #[test]
    fn a_full_row_is_cleared() {
        let mut game = empty_game();
        let width = game.width as usize;
        let last = (game.height as usize - 1) * width;
        for cell in &mut game.cells[last..last + width] {
            *cell = 1;
        }
        assert_eq!({clear}(&mut game), 1);
        assert!(game.cells[last..last + width].iter().all(|cell| *cell == 0));
    }

    #[test]
    fn the_score_counts_cleared_lines() {
        assert_eq!({score}(0), 0);
        assert_eq!({score}(2), {score_step} * 2);
    }
}
