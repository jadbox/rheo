#[cfg(test)]
mod contract {
    use super::*;

    fn open_game() -> {state_ty} {
        let mut game = {state_ty} {
            width: {width},
            height: {height},
            walls: maze({width}, {height}),
            player: ACTOR_START,
            dir: (0, 0),
            pellets: Vec::new(),
            ghosts: Vec::new(),
            score: 0,
            over: false,
        };
        game.player = nearest_free(&game, game.player.0, game.player.1);
        game
    }

    #[test]
    fn the_border_is_wall() {
        let game = open_game();
        for x in 0..game.width {
            assert!(!walkable(&game, x, 0));
            assert!(!walkable(&game, x, game.height - 1));
        }
        for y in 0..game.height {
            if y == PORTAL_ROW {
                assert!(walkable(&game, 0, y));
                assert!(walkable(&game, game.width - 1, y));
                continue;
            }
            assert!(!walkable(&game, 0, y));
            assert!(!walkable(&game, game.width - 1, y));
        }
        if LAYOUT_SYMMETRIC {
            for y in 0..game.height {
                for x in 0..game.width {
                    assert_eq!(
                        game.walls[(y * game.width + x) as usize],
                        game.walls[(y * game.width + game.width - 1 - x) as usize]
                    );
                }
            }
        }
    }

    #[test]
    fn the_player_starts_on_a_free_cell() {
        let game = open_game();
        assert!(walkable(&game, game.player.0, game.player.1));
    }

    #[test]
    fn pellets_fill_only_free_cells() {
        let mut game = open_game();
        {spawn}(&mut game);
        assert!(!game.pellets.is_empty());
        assert!(
            game.pellets
                .iter()
                .all(|(x, y)| walkable(&game, *x, *y))
        );
        assert!(!game.pellets.contains(&game.player));
    }

    #[test]
    fn the_player_moves_only_into_free_cells() {
        let mut game = open_game();
        game.player = nearest_free(&game, 1, 1);
        let start = game.player;
        for dir in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            game.player = start;
            game.dir = dir;
            let target = (start.0 + dir.0, start.1 + dir.1);
            let free = walkable(&game, target.0, target.1);
            {step}(&mut game);
            if free {
                assert_eq!(game.player, target);
            } else {
                assert_eq!(game.player, start);
            }
        }
        if PORTAL_ROW >= 0 {
            game.player = (0, PORTAL_ROW);
            game.dir = (-1, 0);
            {step}(&mut game);
            assert_eq!(game.player, (game.width - 1, PORTAL_ROW));
            game.player = (game.width - 1, PORTAL_ROW);
            game.dir = (1, 0);
            {step}(&mut game);
            assert_eq!(game.player, (0, PORTAL_ROW));
        }
    }

    #[test]
    fn a_collected_pellet_scores() {
        let mut game = open_game();
        {spawn}(&mut game);
        game.player = game.pellets[0];
        let before = game.pellets.len();
        {collect}(&mut game);
        assert_eq!(game.pellets.len(), before - 1);
        assert_eq!(game.score, {score}(1));
    }

    #[test]
    fn a_ghost_on_the_player_ends_the_game() {
        let mut game = open_game();
        game.ghosts.push(game.player);
        {contact}(&mut game);
        assert!(game.over);
    }

    #[test]
    fn clearing_the_pellets_wins() {
        let mut game = open_game();
        {spawn}(&mut game);
        assert!(!{won}(&game));
        game.pellets = vec![game.player];
        {collect}(&mut game);
        assert!({won}(&game));
    }

    #[test]
    fn a_ghost_moves_toward_the_player_or_stays() {
        let mut game = open_game();
        {ghosts_start}(&mut game, 1);
        let before = game.ghosts[0];
        let (px, py) = game.player;
        let distance = move |at: (i32, i32)| (at.0 - px).abs() + (at.1 - py).abs();
        {chase}(&mut game);
        let after = game.ghosts[0];
        assert!(distance(after) <= distance(before));
    }
}
