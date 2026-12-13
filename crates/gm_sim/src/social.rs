//! Social interactions during free time: chats, arguments, mockery, duels.

use crate::character::CharId;
use crate::content::{Activity, ContentDb, Need, TraitFlag};
use crate::ids::thought as th;
use crate::relations::{self, change_opinion, opinion};
use crate::stats::Stat;
use crate::world::{LogCategory, World};

fn has_flag(world: &World, content: &ContentDb, who: CharId, flag: TraitFlag) -> bool {
    world.chars[who].traits.iter().any(|t| content.trait_has_flag(t, flag))
}

/// One Socialize hour: some characters strike up an interaction with someone nearby.
pub fn socialize_hour(world: &mut World, content: &ContentDb) {
    let present = world.ids_where(|c| c.is_active() && c.activity == Activity::Socialize);
    if present.len() < 2 {
        return;
    }
    for &a in &present {
        if !world.rng.chance(content.balance.social.interaction_chance) {
            continue;
        }
        let others: Vec<CharId> = present.iter().copied().filter(|&b| b != a).collect();
        let weights: Vec<f32> = others.iter().map(|&b| (opinion(world, a, b) + 120.0).max(5.0)).collect();
        let Some(i) = world.rng.weighted(&weights) else { continue };
        interact(world, content, a, others[i]);
    }
}

pub fn interact(world: &mut World, content: &ContentDb, a: CharId, b: CharId) {
    let bal = &content.balance.social;
    if has_flag(world, content, a, TraitFlag::MocksCowards)
        && has_flag(world, content, b, TraitFlag::Cowardly)
        && world.rng.chance(bal.mock_chance)
    {
        change_opinion(world, content, b, a, -bal.mock_penalty);
        world.add_thought(content, b, th::MOCKED, Some(a));
        let text = format!("{} mocked {} for cowardice.", world.name(a), world.name(b));
        world.log(LogCategory::Social, false, vec![a, b], text);
        return;
    }
    let dislike = (-opinion(world, a, b)).max(0.0) / 100.0;
    let p_argue = bal.argument_base
        + bal.argument_trait_weight * world.stat(content, a, Stat::ArgumentChance, None)
        + bal.argument_dislike_weight * dislike;
    let friction = crate::faith::friction(world, content, a, b);
    if world.rng.chance(p_argue + friction) {
        argue(world, content, a, b);
        crate::places::note_interaction(world, a, b, "Arguing");
        if friction > 0.0 {
            world.add_thought(content, a, crate::ids::thought::FAITH_CLASH, Some(b));
            world.add_thought(content, b, crate::ids::thought::FAITH_CLASH, Some(a));
        }
        return;
    }
    crate::places::note_interaction(world, a, b, "Chatting");
    let faith_bonus =
        if crate::faith::same_faith(world, a, b) { content.balance.faith.same_faith_chat_bonus } else { 0.0 };
    for (x, y) in [(a, b), (b, a)] {
        let chem = relations::edge(world, x, y).chemistry;
        let warmth = world.stat(content, x, Stat::SocialWarmth, None);
        let delta = bal.chat_base
            + faith_bonus
            + chem * bal.chemistry_weight
            + warmth * bal.warmth_weight
            + world.rng.range_f(-bal.noise, bal.noise);
        change_opinion(world, content, x, y, delta);
        if delta > 2.0 {
            world.add_thought(content, x, th::NICE_CHAT, Some(y));
        }
        crate::mood::restore_need(&mut world.chars[x], Need::Social, 0.1);
    }
}

fn argue(world: &mut World, content: &ContentDb, a: CharId, b: CharId) {
    let bal = &content.balance.social;
    change_opinion(world, content, a, b, -bal.argument_penalty);
    change_opinion(world, content, b, a, -bal.argument_penalty);
    world.add_thought(content, a, th::HAD_ARGUMENT, Some(b));
    world.add_thought(content, b, th::HAD_ARGUMENT, Some(a));
    if relations::kin(world, a).iter().any(|(x, _)| *x == b) {
        crate::faith::deed(world, content, a, crate::content::Deed::KinFeud, 1.0);
        crate::faith::deed(world, content, b, crate::content::Deed::KinFeud, 1.0);
    }
    let hot = world.stat(content, a, Stat::ArgumentChance, None) >= 1.0;
    if hot && opinion(world, a, b) < bal.duel_opinion_threshold && world.rng.chance(bal.duel_chance) {
        duel(world, content, a, b);
    } else {
        let text = format!("{} and {} got into an argument.", world.name(a), world.name(b));
        world.log(LogCategory::Social, false, vec![a, b], text);
    }
}

/// A duel between guildmates: the loser gets hurt, both remember it.
pub fn duel(world: &mut World, content: &ContentDb, a: CharId, b: CharId) {
    let score = |w: &mut World, c: CharId| w.chars[c].level as f32 + w.rng.range_f(0.0, 10.0);
    let (sa, sb) = (score(world, a), score(world, b));
    let (winner, loser) = if sa >= sb { (a, b) } else { (b, a) };
    world.add_thought(content, winner, th::WON_DUEL, Some(loser));
    world.add_thought(content, loser, th::FOUGHT_DUEL, Some(winner));
    change_opinion(world, content, loser, winner, -10.0);
    crate::faith::deed(world, content, winner, crate::content::Deed::Duel, 1.0);
    crate::injury::injure_random(world, content, loser, "a duel");
    let text = format!("{} challenged {} to a duel. {} won.", world.name(a), world.name(b), world.name(winner));
    world.log(LogCategory::Social, true, vec![a, b], text);
}
