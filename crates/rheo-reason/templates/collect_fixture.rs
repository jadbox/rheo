fn apply_fixture({state}: &mut {state_ty}) {
    let Ok(spec) = std::env::var("RHEO_FIXTURE") else {
        return;
    };
    for part in spec.split(',') {
        let Some((key, value)) = part.trim().split_once('=') else {
            continue;
        };
        match (key.trim(), value.trim()) {
            ("actor", "start") => {
                {state}.actor = nearest_free({state}, ACTOR_START.0, ACTOR_START.1);
            }
            ("actor", "portal-left") => {
                if PORTAL_ROW >= 0 {
                    {state}.actor = (0, PORTAL_ROW);
                    {state}.dir = (-1, 0);
                }
            }
            ("actor", "portal-right") => {
                if PORTAL_ROW >= 0 {
                    {state}.actor = ({state}.width - 1, PORTAL_ROW);
                    {state}.dir = (1, 0);
                }
            }
            ("actor", "collectible") => {
                if let Some(cell) = {state}.collectibles.first().copied() {
                    {state}.actor = cell;
                }
            }
            ("collectibles", "actor") => {
                {state}.collectibles = vec![{state}.actor];
            }
            ("collectibles", "none") => {
                {state}.collectibles.clear();
            }
            _ => {}
        }
    }
}
