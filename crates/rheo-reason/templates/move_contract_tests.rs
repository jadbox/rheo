#[cfg(test)]
mod contract {
    use super::*;

    fn open_game() -> {state_ty} {
        let mut game = {state_ty} {
            width: {width},
            height: {height},
            walls: walls({width}, {height}),
            actor: ACTOR_START,
            dir: (0, 0),
            score: 0,
            over: false,
        };
        game.actor = nearest_free(&game, game.actor.0, game.actor.1);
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
    }

    #[test]
    fn the_actor_starts_free_and_moves_only_into_free_cells() {
        let mut game = open_game();
        assert!(walkable(&game, game.actor.0, game.actor.1));
        game.actor = nearest_free(&game, 1, 1);
        let start = game.actor;
        for dir in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            game.actor = start;
            game.dir = dir;
            let target = (start.0 + dir.0, start.1 + dir.1);
            let free = walkable(&game, target.0, target.1);
            {move_actor}(&mut game);
            if free {
                assert_eq!(game.actor, target);
            } else {
                assert_eq!(game.actor, start);
            }
        }
        if PORTAL_ROW >= 0 {
            game.actor = (0, PORTAL_ROW);
            game.dir = (-1, 0);
            {move_actor}(&mut game);
            assert_eq!(game.actor, (game.width - 1, PORTAL_ROW));
        }
    }
}
