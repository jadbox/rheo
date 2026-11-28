#[cfg(test)]
mod contract {
    use super::*;

    #[test]
    fn wrap_stays_on_the_board() {
        for value in -3..{width} + 3 {
            let wrapped = wrap(value, {width});
            assert!(
                (0..{width}).contains(&wrapped),
                "wrap({value}) = {wrapped}"
            );
        }
    }

    #[test]
    fn a_step_moves_by_one_and_wraps() {
        assert_eq!(step((0, 0), (1, 0), {width}, {height}), (1, 0));
        assert_eq!(
            step((0, 0), (-1, 0), {width}, {height}),
            ({width} - 1, 0)
        );
    }

    #[test]
    fn growth_keeps_the_tail() {
        let mut body = vec![(2, 2), (1, 2)];
        advance(&mut body, (3, 2), false);
        assert_eq!(body.len(), 2);
        assert_eq!(body[0], (3, 2));
        advance(&mut body, (4, 2), true);
        assert_eq!(body.len(), 3);
    }

    #[test]
    fn score_counts_by_the_step() {
        assert_eq!(score_for(0), 0);
        assert_eq!(score_for(3), {score_step} * 3);
    }

    #[test]
    fn the_spawn_is_on_the_board() {
        let mut seed = 1;
        let at = {spawn_fn}(&mut seed, {width}, {height}, &[]);
        assert!((0..{width}).contains(&at.0));
        assert!((0..{height}).contains(&at.1));
    }
}
