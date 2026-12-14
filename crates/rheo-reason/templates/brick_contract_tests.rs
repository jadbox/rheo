#[cfg(test)]
mod contract {
    use super::*;

    fn open_game() -> {state_ty} {
        let mut game = {state_ty} {
            width: {width},
            height: {height},
            paddle_x: 0,
            paddle_w: 4,
            ball: (0, 0),
            dir: (1, -1),
            bricks: Vec::new(),
            score: 0,
            won: false,
            over: false,
        };
        {spawn}(&mut game);
        game
    }

    #[test]
    fn the_ball_starts_at_the_center_with_velocity() {
        let game = open_game();
        assert_eq!(game.ball, ({width} / 2, {height} / 2));
        assert!(game.dir.0 != 0 || game.dir.1 != 0);
    }

    #[test]
    fn the_paddle_stays_on_the_board() {
        let mut game = open_game();
        {paddle_move}(&mut game, -100);
        assert_eq!(game.paddle_x, 0);
        {paddle_move}(&mut game, 100);
        assert_eq!(game.paddle_x, game.width - game.paddle_w);
    }

    #[test]
    fn the_ball_reflects_at_an_edge() {
        let mut game = open_game();
        game.ball = (game.width - 1, 5);
        game.dir = (1, 0);
        {step}(&mut game);
        assert_eq!(game.dir.0, -1);
        assert!(game.ball.0 < game.width - 1);
        game.ball = (5, 0);
        game.dir = (0, -1);
        {step}(&mut game);
        assert_eq!(game.dir.1, 1);
        assert!(game.ball.1 >= 0);
    }

    #[test]
    fn a_brick_hit_scores_and_reflects() {
        let mut game = open_game();
        game.bricks = vec![(5, 5)];
        game.ball = (5, 5);
        game.dir = (0, 1);
        {collide}(&mut game);
        assert!(game.bricks.is_empty());
        assert_eq!(game.score, {score}(1));
        assert_eq!(game.dir.1, -1);
        assert!(game.won);
    }

    #[test]
    fn the_paddle_reflects_the_ball() {
        let mut game = open_game();
        game.paddle_x = 2;
        game.ball = (3, game.height - 2);
        game.dir = (0, 1);
        game.bricks = vec![(0, 0)];
        {collide}(&mut game);
        assert_eq!(game.dir.1, -1);
        assert!(!game.over);
    }

    #[test]
    fn missing_the_paddle_loses() {
        let mut game = open_game();
        game.ball = (game.width - 1, game.height - 1);
        game.dir = (0, 1);
        game.bricks = vec![(0, 0)];
        {collide}(&mut game);
        assert!(game.over);
        assert!(!game.won);
    }

    #[test]
    fn bricks_fill_the_board() {
        let mut game = open_game();
        {bricks_fill}(&mut game);
        assert!(!game.bricks.is_empty());
        assert!(
            game.bricks
                .iter()
                .all(|(x, y)| *x > 0 && *x < game.width - 1 && *y > 0 && *y < game.height - 1)
        );
    }
}
