#[cfg(test)]
mod contract {
    use super::*;

    #[test]
    fn collecting_removes_and_scores() {
        let mut game = {state_ty} {
            width: {width},
            height: {height},
            walls: {walls}({width}, {height}),
            actor: (0, 0),
            dir: (0, 0),
            collectibles: Vec::new(),
            score: 0,
            over: false,
        };
        game.actor = nearest_free(&game, {width} / 2, {height} / 2);
        {spawn}(&mut game);
        let target = game.collectibles[0];
        game.actor = target;
        let before = game.collectibles.len();
        {collect_at_actor}(&mut game);
        assert_eq!(game.collectibles.len(), before - 1);
        assert_eq!(game.score, {score}(1));
    }

    #[test]
    fn clearing_the_field_wins() {
        let mut game = {state_ty} {
            width: {width},
            height: {height},
            walls: {walls}({width}, {height}),
            actor: (0, 0),
            dir: (0, 0),
            collectibles: Vec::new(),
            score: 0,
            over: false,
        };
        game.actor = nearest_free(&game, {width} / 2, {height} / 2);
        {spawn}(&mut game);
        assert!(!{goal_met}(&game));
        game.collectibles.clear();
        assert!({goal_met}(&game));
    }
}
