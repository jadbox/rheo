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
            sparse: Vec::new(),
            adversaries: Vec::new(),
            modes: Vec::new(),
            mode_window: 0,
            lives: START_LIVES,
            tick: 0,
            released: Vec::new(),
            wave: 0,
            wave_clock: 0,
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
    fn the_actor_starts_on_a_free_cell() {
        let game = open_game();
        assert!(walkable(&game, game.actor.0, game.actor.1));
    }

    #[test]
    fn collectibles_fill_only_free_cells() {
        let mut game = open_game();
        {spawn}(&mut game);
        assert!(!game.collectibles.is_empty());
        assert!(
            game.collectibles
                .iter()
                .all(|(x, y)| walkable(&game, *x, *y))
        );
        assert!(!game.collectibles.contains(&game.actor));
        assert!(
            game.sparse.iter().all(|(x, y)| walkable(&game, *x, *y)),
            "sparse pickups must be on free cells"
        );
        assert!(game.sparse.iter().all(|cell| !game.collectibles.contains(cell)));
        assert!(!game.sparse.contains(&game.actor));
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
            game.actor = (game.width - 1, PORTAL_ROW);
            game.dir = (1, 0);
            {move_actor}(&mut game);
            assert_eq!(game.actor, (0, PORTAL_ROW));
        }
    }

    #[test]
    fn collectibles_score_and_open_a_power_window() {
        let mut game = open_game();
        {spawn}(&mut game);
        game.actor = game.collectibles[0];
        let before = game.collectibles.len();
        {collect_at_actor}(&mut game);
        assert_eq!(game.collectibles.len(), before - 1);
        assert_eq!(game.score, {score}(1));
        if !game.sparse.is_empty() {
            let mut again = open_game();
            {spawn}(&mut again);
            {place_adversaries}(&mut again, 1);
            again.actor = again.sparse[0];
            let before = again.sparse.len();
            {collect_at_actor}(&mut again);
            assert_eq!(again.sparse.len(), before - 1);
            assert_eq!(again.score, {score}(2));
            assert_eq!(again.mode_window, WINDOW_TICKS);
            assert_eq!(again.modes[0], MODE_EVADE);
            for _ in 0..WINDOW_TICKS {
                {advance_window}(&mut again);
            }
            assert_eq!(again.mode_window, 0);
            assert_eq!(again.modes[0], MODE_PURSUE);
        }
    }

    #[test]
    fn contact_costs_a_life_and_respawns_until_exhausted() {
        let mut game = open_game();
        game.lives = START_LIVES;
        game.adversaries.push(game.actor);
        game.modes.push(MODE_PURSUE);
        {resolve_contact}(&mut game);
        assert!(!game.over);
        assert_eq!(game.lives, START_LIVES - 1);
        let mut evade = open_game();
        evade.adversaries.push(evade.actor);
        evade.modes.push(MODE_EVADE);
        evade.mode_window = 10;
        {resolve_contact}(&mut evade);
        assert!(!evade.over);
        assert_eq!(evade.modes[0], MODE_RETURN);
        assert_eq!(evade.score, {score}(2));
        let mut warn = open_game();
        warn.adversaries.push(warn.actor);
        warn.modes.push(MODE_RETURN);
        {resolve_contact}(&mut warn);
        assert!(!warn.over);
        let mut last = open_game();
        last.lives = 1;
        last.adversaries.push(last.actor);
        last.modes.push(MODE_PURSUE);
        {resolve_contact}(&mut last);
        assert!(last.over);
        assert_eq!(last.lives, 0);
    }

    #[test]
    fn clearing_collectibles_meets_goal() {
        let mut game = open_game();
        {spawn}(&mut game);
        assert!(!{goal_met}(&game));
        game.collectibles = vec![game.actor];
        game.sparse.clear();
        {collect_at_actor}(&mut game);
        assert!({goal_met}(&game));
    }

    #[test]
    fn release_schedule_opens_one_role_at_a_time() {
        let mut game = open_game();
        {place_adversaries}(&mut game, 2);
        assert!(game.released.iter().all(|released| !*released));
        {advance_clock}(&mut game);
        {release_adversaries}(&mut game);
        assert!(game.released[0]);
        for _ in 0..RELEASE_INTERVAL {
            {advance_clock}(&mut game);
            {release_adversaries}(&mut game);
        }
        assert!(game.released[1]);
    }

    #[test]
    fn wave_schedule_alternates_pursue_and_evade() {
        if WAVE_EVADE_TICKS == 0 || WAVE_EVADE_TICKS >= WAVE_INTERVAL {
            return;
        }
        let mut game = open_game();
        {place_adversaries}(&mut game, 1);
        {advance_wave_clock}(&mut game);
        {apply_wave_mode}(&mut game);
        assert_eq!(game.modes[0], MODE_EVADE);
        for _ in 0..WAVE_EVADE_TICKS {
            {advance_wave_clock}(&mut game);
            {apply_wave_mode}(&mut game);
        }
        assert_eq!(game.modes[0], MODE_PURSUE);
    }

    #[test]
    fn an_adversary_moves_toward_the_actor_or_stays() {
        let mut game = open_game();
        {place_adversaries}(&mut game, 1);
        {advance_clock}(&mut game);
        {release_adversaries}(&mut game);
        let before = game.adversaries[0];
        let (px, py) = game.actor;
        let distance = move |at: (i32, i32)| (at.0 - px).abs() + (at.1 - py).abs();
        {advance_adversaries}(&mut game);
        let after = game.adversaries[0];
        assert!(distance(after) <= distance(before));
        if ENCLOSURE_LEFT >= 0 {
            let mut exit_game = open_game();
            {place_adversaries}(&mut exit_game, 1);
            let mut left = false;
            for _ in 0..128 {
                {advance_clock}(&mut exit_game);
                {release_adversaries}(&mut exit_game);
                {advance_adversaries}(&mut exit_game);
                let (gx, gy) = exit_game.adversaries[0];
                if gx <= ENCLOSURE_LEFT || gx >= ENCLOSURE_RIGHT || gy <= ENCLOSURE_TOP || gy >= ENCLOSURE_BOTTOM {
                    left = true;
                    break;
                }
            }
            assert!(left, "adversary stayed inside its enclosure");
        }
    }
}
