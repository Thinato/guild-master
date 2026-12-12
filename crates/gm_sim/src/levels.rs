//! Character levels and XP.

use crate::character::CharId;
use crate::content::{ContentDb, LevelBalance, Need};
use crate::ids::thought as th;
use crate::stats::Stat;
use crate::world::{LogCategory, World};

pub fn xp_to_next(bal: &LevelBalance, level: u32) -> f32 {
    bal.xp_base * bal.xp_growth.powi(level.saturating_sub(1) as i32)
}

/// Multiplier from the level-gap table (gap = enemy level - character level).
pub fn gap_mult(bal: &LevelBalance, char_level: u32, enemy_level: u32) -> f32 {
    let gap = enemy_level as i32 - char_level as i32;
    bal.xp_level_gap
        .iter()
        .rev()
        .find(|r| r.min_gap <= gap)
        .map(|r| r.mult)
        .unwrap_or(0.0)
}

pub fn kill_xp(bal: &LevelBalance, char_level: u32, enemy_level: u32, boss: bool) -> f32 {
    let base = enemy_level as f32 * bal.kill_xp_per_level;
    let mult = if boss { bal.boss_xp_mult } else { 1.0 };
    base * mult * gap_mult(bal, char_level, enemy_level)
}

/// Grant XP (scaled by LearnRate), handling level-ups. Returns levels gained.
pub fn grant_xp(world: &mut World, content: &ContentDb, who: CharId, amount: f32) -> u32 {
    let bal = &content.balance.levels;
    let learn = 1.0 + world.stat(content, who, Stat::LearnRate, None);
    let c = &mut world.chars[who];
    if c.level >= bal.max_level {
        return 0;
    }
    c.xp += amount.max(0.0) * learn;
    let mut gained = 0;
    while c.level < bal.max_level && c.xp >= xp_to_next(bal, c.level) {
        c.xp -= xp_to_next(bal, c.level);
        c.level += 1;
        gained += 1;
    }
    if gained > 0 {
        let (name, level) = (c.full_name(), c.level);
        crate::mood::restore_need(c, Need::Recognition, bal.level_up_recognition);
        world.add_thought(content, who, th::LEVELED_UP, None);
        world.log(
            LogCategory::Level,
            false,
            vec![who],
            format!("{name} reached level {level}."),
        );
        let unlock = content.balance.specs.unlock_level;
        if level >= unlock && level - gained < unlock {
            crate::specs::on_spec_unlocked(world, content, who);
        }
    }
    gained
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_table_shapes_kill_xp() {
        let bal = ContentDb::builtin().balance.levels;
        let even = kill_xp(&bal, 20, 20, false);
        assert!(
            kill_xp(&bal, 20, 24, false) > even,
            "higher-level enemies give more"
        );
        assert!(
            kill_xp(&bal, 20, 15, false) < even,
            "weaker enemies taper off"
        );
        assert_eq!(
            kill_xp(&bal, 20, 10, false),
            0.0,
            "10+ levels below gives nothing"
        );
        assert!(
            kill_xp(&bal, 20, 20, true) > even * 2.0,
            "bosses give bonus XP"
        );
    }

    #[test]
    fn xp_curve_grows() {
        let bal = ContentDb::builtin().balance.levels;
        assert!(xp_to_next(&bal, 50) > xp_to_next(&bal, 10));
    }
}
