//! Stat modifiers: the one mechanism traits, effects, blessings, Divine Tides and gear use.
//! Values are additive deltas: `Damage: 0.1` is +10% damage, `MistakeChance: 0.05` is +5 points.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Stat {
    // Combat
    Damage,
    Healing,
    MaxHp,
    Armor,
    Power,
    CritChance,
    Haste,
    ManaRegen,
    Resist,
    MistakeChance,
    ReactionTime,
    FleeChance,
    CheatDeath,
    // Social, faith, life
    QuitChance,
    LootMood,
    ArgumentChance,
    SocialWarmth,
    BlessingPower,
    FavorGain,
    SpecAcceptance,
    MentorAura,
    LearnRate,
    // Professions
    GatherYield,
    CritFailChance,
    CraftQuality,
    WorkSpeed,
}

/// Damage / effect school. Modifiers with a domain only apply to that domain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Domain {
    Physical,
    Fire,
    Frost,
    Holy,
    Shadow,
    Nature,
    Arcane,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Modifier {
    pub stat: Stat,
    pub value: f32,
    #[serde(default)]
    pub domain: Option<Domain>,
}

impl Modifier {
    /// Does this modifier contribute to a query for `stat` in `domain`?
    /// A domain-less modifier applies to every domain; a domain modifier only to its own.
    pub fn applies(&self, stat: Stat, domain: Option<Domain>) -> bool {
        self.stat == stat && (self.domain.is_none() || self.domain == domain)
    }
}

pub fn sum<'a>(
    mods: impl IntoIterator<Item = &'a Modifier>,
    stat: Stat,
    domain: Option<Domain>,
) -> f32 {
    mods.into_iter()
        .filter(|m| m.applies(stat, domain))
        .map(|m| m.value)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_filtering() {
        let mods = [
            Modifier {
                stat: Stat::Damage,
                value: 0.1,
                domain: None,
            },
            Modifier {
                stat: Stat::Damage,
                value: 0.2,
                domain: Some(Domain::Fire),
            },
            Modifier {
                stat: Stat::Healing,
                value: 0.5,
                domain: None,
            },
        ];
        assert!((sum(&mods, Stat::Damage, Some(Domain::Fire)) - 0.3).abs() < 1e-6);
        assert!((sum(&mods, Stat::Damage, Some(Domain::Frost)) - 0.1).abs() < 1e-6);
        assert!((sum(&mods, Stat::Damage, None) - 0.1).abs() < 1e-6);
    }
}
