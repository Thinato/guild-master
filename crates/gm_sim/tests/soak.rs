//! Headless soak: ten in-game years must run cleanly and produce families and deaths.

use std::sync::Arc;

use gm_sim::character::LifeStatus;
use gm_sim::{ContentDb, NewGame, Sim};

#[test]
fn ten_year_soak_produces_families_and_deaths() {
    let content = Arc::new(ContentDb::builtin());
    let (mut births, mut deaths, mut partners) = (0, 0, 0);
    for seed in 1..=3 {
        let mut sim = Sim::new(content.clone(), &NewGame { seed, ..Default::default() });
        sim.world.auto_spec = true;
        sim.run_days(10 * 84);
        for c in sim.world.chars.values() {
            assert!((0.0..=100.0).contains(&c.mood));
            if matches!(c.status, LifeStatus::Dead { .. }) {
                deaths += 1;
            }
            if !c.parents.is_empty() {
                births += 1;
            }
        }
        partners += sim
            .world
            .log
            .iter()
            .filter(|e| e.text.contains("are now partners") || e.text.contains("They said yes"))
            .count();
        assert!(sim.world.active_ids().len() >= 6, "seed {seed}: guild collapsed");
    }
    assert!(births > 0, "no births in 30 guild-years");
    assert!(deaths > 0, "no deaths in 30 guild-years");
    assert!(partners > 0, "no partnerships in 30 guild-years");
}
