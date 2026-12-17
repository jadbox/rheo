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
            collectibles: Vec::new(),
            adversaries: Vec::new(),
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
    fn collectibles_fill_free_cells_and_score() {
        let mut game = open_game();
        {spawn}(&mut game);
        assert!(!game.collectibles.is_empty());
        assert!(game.collectibles.iter().all(|(x, y)| walkable(&game, *x, *y)));
        assert!(!game.collectibles.contains(&game.actor));
        game.actor = game.collectibles[0];
        let before = game.collectibles.len();
        {collect_at_actor}(&mut game);
        assert_eq!(game.collectibles.len(), before - 1);
        assert_eq!(game.score, {score}(1));
    }

    #[test]
    fn the_actor_moves_only_into_free_cells() {
        let mut game = open_game();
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

    #[test]
    fn contact_ends_the_game_and_clearing_wins() {
        let mut game = open_game();
        {place_adversaries}(&mut game, 1);
        assert_eq!(game.adversaries.len(), 1);
        game.adversaries[0] = game.actor;
        {resolve_contact}(&mut game);
        assert!(game.over);

        let mut cleared = open_game();
        {spawn}(&mut cleared);
        assert!(!{goal_met}(&cleared));
        cleared.collectibles = vec![cleared.actor];
        {collect_at_actor}(&mut cleared);
        assert!({goal_met}(&cleared));
    }

    #[test]
    fn an_adversary_moves_toward_the_actor_or_stays() {
        let mut game = open_game();
        {place_adversaries}(&mut game, 1);
        let before = game.adversaries[0];
        let (px, py) = game.actor;
        let distance = |at: (i32, i32)| (at.0 - px).abs() + (at.1 - py).abs();
        {advance_adversaries}(&mut game);
        let after = game.adversaries[0];
        assert!(distance(after) <= distance(before));
    }
}
