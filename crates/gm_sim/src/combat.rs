//! Headless real-time combat with pause: a party against an encounter, stepped at a fixed dt.
//!
//! A `Battle` is self-contained (it snapshots everything it needs from the world at start), so
//! a presentation layer can step it frame by frame, pause it, and send orders. `resolve`
//! applies the outcome back to the world: XP, deeds, deaths, injuries, thoughts, bonds.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::CharId;
use crate::content::{
    AbilityDef, AbilityKind, BossAbilityKind, CombatBalance, Condition, ContentDb, Deed, Gambit, Role, TargetRule,
};
use crate::ids::thought as th;
use crate::relations;
use crate::rng::Rng;
use crate::stats::{Domain, Stat};
use crate::world::{LogCategory, World};

const DOMAINS: [Domain; 7] =
    [Domain::Physical, Domain::Fire, Domain::Frost, Domain::Holy, Domain::Shadow, Domain::Nature, Domain::Arcane];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Party,
    Enemy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnitState {
    Fighting,
    Downed,
    Dead,
    Fled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Victory,
    Wipe,
    Retreat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Buff {
    pub stat: Stat,
    pub domain: Option<Domain>,
    pub value: f32,
    pub until: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cast {
    pub ability: usize,
    pub ends_at: f32,
    pub interrupted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub idx: usize,
    pub side: Side,
    pub char_id: Option<CharId>,
    pub enemy_id: Option<String>,
    pub name: String,
    pub role: Role,
    pub level: u32,
    pub boss: bool,
    pub undead: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub mana: f32,
    pub max_mana: f32,
    pub shield: f32,
    pub power: f32,
    pub armor: f32,
    pub pos: [f32; 2],
    pub move_to: Option<[f32; 2]>,
    /// Time when a pending move starts (reaction delay).
    pub move_at: f32,
    pub state: UnitState,
    pub target: Option<usize>,
    pub next_action: f32,
    pub cooldowns: BTreeMap<String, f32>,
    pub gambits: Vec<Gambit>,
    pub abilities: Vec<String>,
    pub buffs: Vec<Buff>,
    // Character modifiers, captured at battle start.
    pub damage_mod: BTreeMap<Domain, f32>,
    pub resist: BTreeMap<Domain, f32>,
    pub healing_mod: f32,
    pub mistake: f32,
    pub reaction: f32,
    pub flee: f32,
    pub crit: f32,
    pub haste: f32,
    pub mana_regen: f32,
    pub vendetta: Option<String>,
    pub pulls_early: bool,
    // Enemy-only
    pub swing: f32,
    pub swing_timer: f32,
    pub enemy_damage: f32,
    pub enemy_domain: Domain,
    pub threat: BTreeMap<usize, f32>,
    pub ability_next: Vec<f32>,
    pub cast: Option<Cast>,
    // Report
    pub damage_done: f32,
    pub healing_done: f32,
    pub mistakes: u32,
    pub interrupts: u32,
    pub downed_by: Option<String>,
}

impl Unit {
    pub fn fighting(&self) -> bool {
        self.state == UnitState::Fighting
    }
    pub fn hp_frac(&self) -> f32 {
        if self.max_hp <= 0.0 { 0.0 } else { self.hp / self.max_hp }
    }
    fn buff_sum(&self, stat: Stat, domain: Option<Domain>) -> f32 {
        self.buffs
            .iter()
            .filter(|b| b.stat == stat && (b.domain.is_none() || b.domain == domain))
            .map(|b| b.value)
            .sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hazard {
    pub name: String,
    pub pos: [f32; 2],
    pub radius: f32,
    pub dps: f32,
    pub domain: Option<Domain>,
    pub until: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    Info,
    Mistake,
    Down,
    Kill,
    Mechanic,
    Social,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CombatEvent {
    pub t: f32,
    pub kind: EventKind,
    pub text: String,
}

/// The guild master's plan for a fight.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Plan {
    /// Who handles interrupts. None = anyone who can.
    pub interrupter: Option<CharId>,
    /// Boss health fraction at which major cooldowns go off (1.0 = on the pull).
    pub cooldowns_at: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Order {
    Focus(usize),
    PullBack,
    UseCooldowns,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Battle {
    pub encounter: String,
    pub time: f32,
    pub units: Vec<Unit>,
    pub hazards: Vec<Hazard>,
    pub events: Vec<CombatEvent>,
    pub outcome: Option<Outcome>,
    pub rng: Rng,
    pub bal: CombatBalance,
    pub cohesion: f32,
    pub snowball: f32,
    pub interrupter: Option<usize>,
    pub cooldowns_at: f32,
    pub use_cooldowns: bool,
    pub focus: Option<usize>,
    pub retreat: bool,
    pub enraged: bool,
    /// Everyone but the early puller waits until this time.
    pub start_delay: f32,
    pub puller: Option<usize>,
    /// Pairwise opinions (party unit idx -> idx), captured at start.
    pub opinions: BTreeMap<(usize, usize), f32>,
    pub friend_threshold: f32,
    pub blames: Vec<(usize, usize)>,
    pub covers: Vec<(usize, usize)>,
    pub rage_quits: Vec<(usize, usize)>,
    pub kills: Vec<(usize, usize)>,
    /// Bandages the party carries for the downed (set by the expedition before resolving).
    pub field_care: u32,
    #[serde(skip)]
    enemy_defs: BTreeMap<String, crate::content::EnemyDef>,
    #[serde(skip)]
    ability_defs: BTreeMap<String, AbilityDef>,
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn char_unit(world: &World, content: &ContentDb, id: CharId, idx: usize, bal: &CombatBalance) -> Unit {
    let c = &world.chars[id];
    let class = &content.classes[&c.class];
    let spec = c.spec.as_deref().and_then(|s| class.spec(s));
    let role = spec.map(|s| s.role).unwrap_or(Role::Damage);
    let stat = |s: Stat| world.stat(content, id, s, None);
    let lvl = c.level as f32;
    let mut max_hp = (class.base_hp + class.hp_per_level * lvl) * (1.0 + stat(Stat::MaxHp));
    let mut armor = bal.armor_by_type.get(&class.armor).copied().unwrap_or(0.0) + stat(Stat::Armor) * 100.0;
    if role == Role::Tank {
        max_hp *= 1.0 + bal.tank_hp_bonus;
        armor += bal.tank_armor_bonus;
    }
    let power = (class.base_power + class.power_per_level * lvl) * (1.0 + stat(Stat::Power));
    let gambits = spec.map(|s| s.gambits.clone()).unwrap_or_else(|| class.default_gambits.clone());
    let abilities = content
        .abilities
        .values()
        .filter(|a| a.class == c.class && c.level >= a.unlock && (a.spec.is_none() || a.spec == c.spec))
        .map(|a| a.id.clone())
        .collect();
    let mood_term = (50.0 - c.mood) / 100.0 * bal.mood_mistake_weight;
    let ranged = content
        .abilities
        .values()
        .filter(|a| a.class == c.class && a.kind == AbilityKind::Damage && (a.spec.is_none() || a.spec == c.spec))
        .map(|a| a.range)
        .fold(0.0, f32::max);
    let start_x = match role {
        Role::Tank => -4.0,
        _ if ranged > 5.0 => -11.0,
        _ => -5.0,
    };
    Unit {
        idx,
        side: Side::Party,
        char_id: Some(id),
        enemy_id: None,
        name: c.name.clone(),
        role,
        level: c.level,
        boss: false,
        undead: false,
        hp: max_hp,
        max_hp,
        mana: class.base_mana + class.mana_per_level * lvl,
        max_mana: class.base_mana + class.mana_per_level * lvl,
        shield: 0.0,
        power,
        armor,
        pos: [start_x, (idx as f32 - 2.0) * bal.party_spacing],
        move_to: None,
        move_at: 0.0,
        state: UnitState::Fighting,
        target: None,
        next_action: 0.0,
        cooldowns: BTreeMap::new(),
        gambits,
        abilities,
        buffs: Vec::new(),
        damage_mod: DOMAINS.iter().map(|d| (*d, world.stat(content, id, Stat::Damage, Some(*d)))).collect(),
        resist: DOMAINS.iter().map(|d| (*d, world.stat(content, id, Stat::Resist, Some(*d)))).collect(),
        healing_mod: stat(Stat::Healing),
        mistake: (bal.base_mistake + stat(Stat::MistakeChance) + mood_term).max(0.0),
        reaction: (bal.base_reaction + stat(Stat::ReactionTime)).max(0.1),
        flee: stat(Stat::FleeChance).max(0.0),
        crit: bal.crit_base + stat(Stat::CritChance),
        haste: stat(Stat::Haste),
        mana_regen: (class.base_mana + class.mana_per_level * lvl)
            * bal.mana_regen_frac
            * (1.0 + stat(Stat::ManaRegen)),
        vendetta: c.vendetta.as_ref().map(|v| v.enemy.clone()),
        pulls_early: c.traits.iter().any(|t| content.trait_has_flag(t, crate::content::TraitFlag::PullsEarly)),
        swing: 0.0,
        swing_timer: 0.0,
        enemy_damage: 0.0,
        enemy_domain: Domain::Physical,
        threat: BTreeMap::new(),
        ability_next: Vec::new(),
        cast: None,
        damage_done: 0.0,
        healing_done: 0.0,
        mistakes: 0,
        interrupts: 0,
        downed_by: None,
    }
}

fn enemy_unit(world: &World, content: &ContentDb, enemy: &str, idx: usize, slot: usize) -> Unit {
    let d = &content.enemies[enemy];
    let mut u = enemy_unit_from_def(d, idx, slot);
    u.pos = [6.0 + slot as f32 * 1.5, (slot as f32 - 1.0) * 2.5];
    // Divine Tides strengthen or weaken enemies' domains too.
    u.damage_mod =
        DOMAINS.iter().map(|dm| (*dm, crate::faith::tide_stat(world, content, Stat::Damage, Some(*dm)))).collect();
    u.enemy_damage = d.damage * (1.0 + u.damage_mod[&d.domain]);
    u
}

impl Battle {
    pub fn new(
        world: &mut World,
        content: &ContentDb,
        encounter: &str,
        party: &[CharId],
        enemies: &[String],
        plan: &Plan,
    ) -> Battle {
        let bal = content.balance.combat.clone();
        let seed = world.rng.range_i(0, i64::MAX) as u64;
        let mut units: Vec<Unit> =
            party.iter().enumerate().map(|(i, &id)| char_unit(world, content, id, i, &bal)).collect();
        // Tank-and-healer duos who have survived enough runs together fight better.
        for i in 0..units.len() {
            for j in 0..units.len() {
                let (a, b) = (&units[i], &units[j]);
                if a.role == Role::Tank && b.role == Role::Healer {
                    let runs = relations::get(world, a.char_id.unwrap(), b.char_id.unwrap()).map(|r| r.runs_together);
                    if runs.unwrap_or(0) >= bal.duo_runs_for_synergy {
                        for k in [i, j] {
                            units[k].buffs.push(Buff {
                                stat: Stat::Damage,
                                domain: None,
                                value: bal.duo_synergy,
                                until: f32::MAX,
                            });
                            units[k].healing_mod += bal.duo_synergy;
                        }
                    }
                }
            }
        }
        let n = units.len();
        for (slot, e) in enemies.iter().enumerate() {
            units.push(enemy_unit(world, content, e, n + slot, slot));
        }
        let mut opinions = BTreeMap::new();
        for a in 0..n {
            for b in 0..n {
                if a != b {
                    opinions.insert((a, b), relations::opinion(world, party[a], party[b]));
                }
            }
        }
        let interrupter = plan.interrupter.and_then(|c| party.iter().position(|&p| p == c));
        let mut b = Battle {
            encounter: encounter.to_string(),
            time: 0.0,
            units,
            hazards: Vec::new(),
            events: Vec::new(),
            outcome: None,
            rng: Rng::new(seed),
            bal,
            cohesion: relations::cohesion(world, party),
            snowball: 0.0,
            interrupter,
            cooldowns_at: plan.cooldowns_at.unwrap_or(1.0),
            use_cooldowns: false,
            focus: None,
            retreat: false,
            enraged: false,
            start_delay: 0.0,
            puller: None,
            opinions,
            friend_threshold: content.balance.social.friend_threshold,
            blames: Vec::new(),
            covers: Vec::new(),
            rage_quits: Vec::new(),
            kills: Vec::new(),
            field_care: 0,
            enemy_defs: content.enemies.clone(),
            ability_defs: content.abilities.clone(),
        };
        // Tanks open with threat ("charging in first").
        for i in 0..n {
            if b.units[i].role == Role::Tank {
                for e in n..b.units.len() {
                    b.units[e].threat.insert(i, b.bal.opener_threat);
                }
            }
        }
        // A hothead may pull early, before the party is in position.
        if let Some(p) = (0..n).find(|&i| b.units[i].pulls_early && b.units[i].role != Role::Tank)
            && b.rng.chance(b.bal.pull_early_chance)
        {
            b.puller = Some(p);
            b.start_delay = b.bal.early_pull_delay;
            for e in n..b.units.len() {
                b.units[e].threat.insert(p, b.bal.opener_threat * b.bal.early_pull_threat_mult);
            }
            let text = format!("{} charges in before the party is ready!", b.units[p].name);
            b.event(EventKind::Mistake, text);
            b.on_mistake(p);
        }
        b.event(EventKind::Info, format!("Encounter: {encounter}."));
        b
    }

    /// Rebuild content-derived lookups after deserializing a battle.
    pub fn attach(&mut self, content: &ContentDb) {
        self.enemy_defs = content.enemies.clone();
        self.ability_defs = content.abilities.clone();
    }

    fn event(&mut self, kind: EventKind, text: String) {
        self.events.push(CombatEvent { t: self.time, kind, text });
    }

    pub fn party(&self) -> impl Iterator<Item = &Unit> {
        self.units.iter().filter(|u| u.side == Side::Party)
    }

    fn enemies_alive(&self) -> Vec<usize> {
        self.units.iter().filter(|u| u.side == Side::Enemy && u.fighting()).map(|u| u.idx).collect()
    }

    fn party_fighting(&self) -> Vec<usize> {
        self.units.iter().filter(|u| u.side == Side::Party && u.fighting()).map(|u| u.idx).collect()
    }

    pub fn boss_hp_frac(&self) -> Option<f32> {
        self.units.iter().find(|u| u.boss && u.side == Side::Enemy).map(|u| u.hp_frac())
    }

    pub fn order(&mut self, order: Order) {
        match order {
            Order::Focus(i) if i < self.units.len() && self.units[i].side == Side::Enemy => {
                self.focus = Some(i);
                let text = format!("Orders: focus {}.", self.units[i].name);
                self.event(EventKind::Info, text);
            }
            Order::Focus(_) => {}
            Order::PullBack => self.retreat = true,
            Order::UseCooldowns => {
                self.use_cooldowns = true;
                self.event(EventKind::Info, "Orders: use cooldowns now!".into());
            }
        }
    }

    /// Mistake chance for a party unit right now (snowballs in feuding parties).
    fn mistake_chance(&self, i: usize) -> f32 {
        let b = &self.bal;
        let snow = self.snowball * b.snowball_weight * (1.0 - self.cohesion).max(0.0);
        (self.units[i].mistake + snow - self.cohesion * b.cohesion_weight).clamp(0.0, 0.95)
    }

    fn roll_mistake(&mut self, i: usize) -> bool {
        let p = self.mistake_chance(i);
        self.rng.chance(p)
    }

    /// Party chemistry: friends cover, disliked partners get blamed, the worst rage-quit.
    fn on_mistake(&mut self, who: usize) {
        self.units[who].mistakes += 1;
        self.snowball += 1.0;
        for other in self.party_fighting() {
            if other == who {
                continue;
            }
            let op = self.opinions.get(&(other, who)).copied().unwrap_or(0.0);
            if op >= self.friend_threshold {
                self.snowball = (self.snowball - self.bal.cover_snowball_relief).max(0.0);
                self.covers.push((other, who));
            } else if op < 0.0 {
                self.blames.push((other, who));
                if op < self.bal.rage_quit_opinion && self.rng.chance(self.bal.rage_quit_chance) {
                    self.units[other].state = UnitState::Fled;
                    self.rage_quits.push((other, who));
                    let text = format!(
                        "{} has had enough of {} and rage-quits the fight!",
                        self.units[other].name, self.units[who].name
                    );
                    self.event(EventKind::Social, text);
                }
            }
        }
    }

    fn hurt(&mut self, target: usize, amount: f32, domain: Option<Domain>, source: Option<usize>, threat_mult: f32) {
        let t = &self.units[target];
        if !t.fighting() || amount <= 0.0 {
            return;
        }
        let mut dmg = amount;
        if let Some(d) = domain {
            dmg *= (1.0 - t.resist.get(&d).copied().unwrap_or(0.0)).max(0.1);
        }
        if domain == Some(Domain::Physical) || domain.is_none() {
            dmg *= 1.0 - t.armor / (t.armor + self.bal.armor_k);
        }
        let t = &mut self.units[target];
        let absorbed = dmg.min(t.shield);
        t.shield -= absorbed;
        dmg -= absorbed;
        t.hp -= dmg;
        if let Some(s) = source {
            self.units[s].damage_done += dmg + absorbed;
            if self.units[target].side == Side::Enemy {
                *self.units[target].threat.entry(s).or_default() += (dmg + absorbed) * threat_mult;
            }
        }
        if self.units[target].hp <= 0.0 {
            self.units[target].hp = 0.0;
            match self.units[target].side {
                Side::Enemy => {
                    self.units[target].state = UnitState::Dead;
                    if let Some(s) = source {
                        self.kills.push((s, target));
                    }
                    let text = format!("{} is slain.", self.units[target].name);
                    self.event(EventKind::Kill, text);
                }
                Side::Party => {
                    self.units[target].state = UnitState::Downed;
                    self.units[target].downed_by = source.and_then(|s| self.units[s].enemy_id.clone());
                    let text = format!("{} goes down!", self.units[target].name);
                    self.event(EventKind::Down, text);
                    self.on_ally_down();
                }
            }
        }
    }

    fn on_ally_down(&mut self) {
        for i in self.party_fighting() {
            let flee = self.units[i].flee;
            if flee > 0.0 && self.rng.chance(flee) {
                self.units[i].state = UnitState::Fled;
                let text = format!("{} panics and flees!", self.units[i].name);
                self.event(EventKind::Social, text);
            }
        }
    }

    fn heal(&mut self, target: usize, amount: f32, source: usize) {
        let t = &mut self.units[target];
        if !t.fighting() {
            return;
        }
        let gained = amount.min(t.max_hp - t.hp).max(0.0);
        t.hp += gained;
        self.units[source].healing_done += gained;
    }

    /// Advance the battle by one fixed step.
    pub fn step(&mut self) {
        if self.outcome.is_some() {
            return;
        }
        let dt = self.bal.dt;
        self.time += dt;
        let now = self.time;
        self.hazards.retain(|h| h.until > now);
        for u in &mut self.units {
            u.buffs.retain(|b| b.until > now);
        }
        if self.retreat {
            for i in self.party_fighting() {
                self.units[i].state = UnitState::Fled;
            }
            self.event(EventKind::Info, "The party pulls back.".into());
            self.outcome = Some(Outcome::Retreat);
            return;
        }
        self.boss_abilities();
        self.resolve_casts();
        // Pools burn whoever stands in them.
        let hazards = self.hazards.clone();
        for h in &hazards {
            for i in self.party_fighting() {
                if dist(self.units[i].pos, h.pos) <= h.radius {
                    self.hurt(i, h.dps * dt, h.domain, None, 0.0);
                }
            }
        }
        if !self.use_cooldowns && self.boss_hp_frac().is_some_and(|f| f <= self.cooldowns_at) && now > 2.0 {
            self.use_cooldowns = true;
        }
        for i in self.party_fighting() {
            self.party_act(i);
        }
        self.use_cooldowns = false;
        for i in self.enemies_alive() {
            self.enemy_act(i);
        }
        if self.enemies_alive().is_empty() {
            self.outcome = Some(Outcome::Victory);
            self.event(EventKind::Info, "Victory!".into());
        } else if self.party_fighting().is_empty() {
            let any_downed = self.party().any(|u| u.state == UnitState::Downed);
            self.outcome = Some(if any_downed { Outcome::Wipe } else { Outcome::Retreat });
            self.event(
                EventKind::Info,
                if any_downed { "The party wipes.".into() } else { "Everyone has fled.".into() },
            );
        } else if now >= self.bal.time_limit {
            self.retreat = true;
        }
    }

    pub fn run(&mut self) {
        while self.outcome.is_none() {
            self.step();
        }
    }

    fn boss_abilities(&mut self) {
        let now = self.time;
        for e in self.enemies_alive() {
            let id = self.units[e].enemy_id.clone().unwrap();
            let abilities = self.enemy_defs[&id].abilities.clone();
            for (ai, ab) in abilities.iter().enumerate() {
                if now < self.units[e].ability_next[ai] {
                    continue;
                }
                self.units[e].ability_next[ai] += ab.every;
                let dmg = ab.damage * self.enemy_mult(e, ab.domain);
                let party = self.party_fighting();
                if party.is_empty() {
                    return;
                }
                match &ab.kind {
                    BossAbilityKind::Cleave(radius) => {
                        let Some(t) = self.units[e].target.filter(|t| self.units[*t].fighting()) else { continue };
                        let tpos = self.units[t].pos;
                        self.hurt(t, dmg, ab.domain, Some(e), 0.0);
                        let near: Vec<usize> =
                            party.into_iter().filter(|&i| i != t && dist(self.units[i].pos, tpos) <= *radius).collect();
                        for i in near {
                            if self.roll_mistake(i) {
                                let text = format!(
                                    "{} stood in front of {} and ate a {}.",
                                    self.units[i].name, self.units[e].name, ab.name
                                );
                                self.event(EventKind::Mistake, text);
                                self.hurt(i, dmg, ab.domain, Some(e), 0.0);
                                self.on_mistake(i);
                            }
                        }
                    }
                    BossAbilityKind::GroundPool(radius, dps, duration) => {
                        let victim = party[self.rng.index(party.len())];
                        let center = self.units[victim].pos;
                        let pool_dps = dps * self.enemy_mult(e, ab.domain);
                        self.hazards.push(Hazard {
                            name: ab.name.clone(),
                            pos: center,
                            radius: *radius,
                            dps: pool_dps,
                            domain: ab.domain,
                            until: now + duration,
                        });
                        let text = format!("{} casts {}.", self.units[e].name, ab.name);
                        self.event(EventKind::Mechanic, text);
                        let inside: Vec<usize> =
                            party.into_iter().filter(|&i| dist(self.units[i].pos, center) <= *radius).collect();
                        for i in inside {
                            let p = self.units[i].pos;
                            let mut away = [p[0] - center[0], p[1] - center[1]];
                            let len = (away[0] * away[0] + away[1] * away[1]).sqrt();
                            if len < 0.01 {
                                away = [-1.0, 0.0];
                            } else {
                                away = [away[0] / len, away[1] / len];
                            }
                            let out = [center[0] + away[0] * (radius + 1.0), center[1] + away[1] * (radius + 1.0)];
                            let reaction = self.units[i].reaction;
                            let mistake = self.roll_mistake(i);
                            self.units[i].move_to = Some(out);
                            self.units[i].move_at =
                                now + reaction + if mistake { self.bal.mistake_stand_time } else { 0.0 };
                            if mistake {
                                let text = format!("{} stands in the {}.", self.units[i].name, ab.name.to_lowercase());
                                self.event(EventKind::Mistake, text);
                                self.on_mistake(i);
                            }
                        }
                    }
                    BossAbilityKind::RaidWide => {
                        let text = format!("{} unleashes {}!", self.units[e].name, ab.name);
                        self.event(EventKind::Mechanic, text);
                        for i in party {
                            self.hurt(i, dmg, ab.domain, Some(e), 0.0);
                        }
                    }
                    BossAbilityKind::Cast(cast_time) => {
                        self.units[e].cast = Some(Cast { ability: ai, ends_at: now + cast_time, interrupted: false });
                        let text = format!("{} begins casting {}!", self.units[e].name, ab.name);
                        self.event(EventKind::Mechanic, text);
                    }
                    BossAbilityKind::Summon(add, count) => {
                        let text = format!("{} uses {}!", self.units[e].name, ab.name);
                        self.event(EventKind::Mechanic, text);
                        for k in 0..*count {
                            let idx = self.units.len();
                            let mut u = enemy_unit_from_def(&self.enemy_defs[add], idx, k as usize);
                            u.damage_mod = self.units[e].damage_mod.clone();
                            u.enemy_damage *= 1.0 + u.damage_mod.get(&u.enemy_domain).copied().unwrap_or(0.0);
                            u.pos = [self.units[e].pos[0] + 2.0, self.units[e].pos[1] + k as f32 * 2.0 - 1.0];
                            self.units.push(u);
                        }
                    }
                    BossAbilityKind::Enrage => {
                        self.enraged = true;
                        let text = format!("{} becomes enraged!", self.units[e].name);
                        self.event(EventKind::Mechanic, text);
                    }
                }
            }
        }
    }

    fn enemy_mult(&self, e: usize, domain: Option<Domain>) -> f32 {
        let u = &self.units[e];
        let tide = domain.map(|d| u.damage_mod.get(&d).copied().unwrap_or(0.0)).unwrap_or(0.0);
        let enrage = if self.enraged && u.boss { self.bal.enrage_mult } else { 1.0 };
        (1.0 + tide) * enrage
    }

    fn resolve_casts(&mut self) {
        let now = self.time;
        for e in self.enemies_alive() {
            let Some(cast) = self.units[e].cast.clone() else { continue };
            if now < cast.ends_at {
                continue;
            }
            self.units[e].cast = None;
            if cast.interrupted {
                continue;
            }
            let id = self.units[e].enemy_id.clone().unwrap();
            let ab = self.enemy_defs[&id].abilities[cast.ability].clone();
            let dmg = ab.damage * self.enemy_mult(e, ab.domain);
            let text = format!("{} completes {}! Nobody stopped it.", self.units[e].name, ab.name);
            self.event(EventKind::Mechanic, text);
            for i in self.party_fighting() {
                self.hurt(i, dmg, ab.domain, Some(e), 0.0);
            }
        }
    }

    fn move_toward(&mut self, i: usize, dest: [f32; 2]) -> bool {
        let step = self.bal.move_speed * self.bal.dt;
        let p = self.units[i].pos;
        let d = dist(p, dest);
        if d <= step {
            self.units[i].pos = dest;
            true
        } else {
            self.units[i].pos = [p[0] + (dest[0] - p[0]) / d * step, p[1] + (dest[1] - p[1]) / d * step];
            false
        }
    }

    fn party_act(&mut self, i: usize) {
        let now = self.time;
        let u = &mut self.units[i];
        u.mana = (u.mana + u.mana_regen * self.bal.dt).min(u.max_mana);
        if now < self.start_delay && self.puller != Some(i) {
            return;
        }
        if let Some(dest) = self.units[i].move_to {
            if now >= self.units[i].move_at && self.move_toward(i, dest) {
                self.units[i].move_to = None;
            }
            return;
        }
        if now < self.units[i].next_action {
            return;
        }
        // Major cooldowns first when ordered or when the plan says so.
        if self.use_cooldowns {
            let majors: Vec<String> = self.units[i]
                .abilities
                .iter()
                .filter(|a| {
                    let d = &self.ability_defs[*a];
                    d.major && matches!(d.kind, AbilityKind::Buff | AbilityKind::Shield)
                })
                .cloned()
                .collect();
            for a in majors {
                if self.ready(i, &a) {
                    let target = Some(i);
                    self.execute(i, &a, target);
                    return;
                }
            }
        }
        let gambits = self.units[i].gambits.clone();
        for g in gambits {
            if !self.units[i].abilities.contains(&g.ability) || !self.ready(i, &g.ability) {
                continue;
            }
            let Some(target) = self.condition_target(i, &g) else { continue };
            let def = self.ability_defs[&g.ability].clone();
            let needs_range = matches!(def.target, TargetRule::Enemy | TargetRule::LowestAlly) && def.range > 0.0;
            if needs_range && let Some(t) = target {
                let range = def.range;
                if dist(self.units[i].pos, self.units[t].pos) > range {
                    let tp = self.units[t].pos;
                    let p = self.units[i].pos;
                    let d = dist(p, tp);
                    let stop = [tp[0] + (p[0] - tp[0]) / d * (range * 0.8), tp[1] + (p[1] - tp[1]) / d * (range * 0.8)];
                    self.move_toward(i, stop);
                    return;
                }
            }
            if def.kind == AbilityKind::Interrupt
                && let Some(t) = target
            {
                // Too slow, or fumbles it: a mistake that lets the cast through.
                let remaining = self.units[t].cast.as_ref().map(|c| c.ends_at - now).unwrap_or(0.0);
                if self.units[i].reaction > remaining + 0.25 || self.roll_mistake(i) {
                    let text = format!("{} fumbles the interrupt on {}!", self.units[i].name, self.units[t].name);
                    self.event(EventKind::Mistake, text);
                    self.on_mistake(i);
                    self.units[i].cooldowns.insert(g.ability.clone(), now + def.cooldown);
                    self.units[i].next_action = now + self.bal.gcd;
                    return;
                }
            }
            self.execute(i, &g.ability, target);
            return;
        }
    }

    fn ready(&self, i: usize, ability: &str) -> bool {
        let u = &self.units[i];
        let def = &self.ability_defs[ability];
        u.cooldowns.get(ability).is_none_or(|&t| t <= self.time) && u.mana >= def.mana
    }

    fn pick_enemy(&self, i: usize) -> Option<usize> {
        let alive = self.enemies_alive();
        if let Some(f) = self.focus.filter(|f| alive.contains(f)) {
            return Some(f);
        }
        if self.units[i].role == Role::Tank {
            // Tanks grab whatever is hitting someone else.
            if let Some(e) = alive
                .iter()
                .copied()
                .find(|&e| self.units[e].target.is_some_and(|t| t != i && self.units[t].role != Role::Tank))
            {
                return Some(e);
            }
        }
        if let Some(t) = self.units[i].target.filter(|t| alive.contains(t)) {
            return Some(t);
        }
        alive.iter().copied().find(|&e| !self.units[e].boss).or_else(|| alive.first().copied())
    }

    /// Does the gambit's condition hold? Returns the target (None for untargeted abilities).
    fn condition_target(&mut self, i: usize, g: &Gambit) -> Option<Option<usize>> {
        let def = self.ability_defs[&g.ability].clone();
        let party = self.party_fighting();
        let lowest = party.iter().copied().min_by(|a, b| self.units[*a].hp_frac().total_cmp(&self.units[*b].hp_frac()));
        let holds = match &g.when {
            Condition::Always => true,
            Condition::AllyHpBelow(x) => lowest.is_some_and(|l| self.units[l].hp_frac() < *x),
            Condition::SelfHpBelow(x) => self.units[i].hp_frac() < *x,
            Condition::PartyHpBelow(x) => {
                party.iter().map(|&p| self.units[p].hp_frac()).sum::<f32>() / (party.len().max(1) as f32) < *x
            }
            Condition::EnemyCasting => {
                let assigned = self.interrupter.filter(|&k| self.units[k].fighting());
                let mine = assigned.is_none_or(|k| k == i);
                let caster = self
                    .enemies_alive()
                    .into_iter()
                    .find(|&e| self.units[e].cast.as_ref().is_some_and(|c| !c.interrupted));
                if let (true, Some(c)) = (mine, caster) {
                    return Some(Some(c));
                }
                false
            }
            Condition::TargetNotOnTank => {
                let loose = self
                    .enemies_alive()
                    .into_iter()
                    .find(|&e| self.units[e].target.is_some_and(|t| t != i && self.units[t].role != Role::Tank));
                if let Some(e) = loose {
                    return Some(Some(e));
                }
                false
            }
            Condition::BossHpBelow(x) => self.boss_hp_frac().is_some_and(|f| f < *x),
            Condition::TimeAfter(t) => self.time > *t,
        };
        if !holds {
            return None;
        }
        Some(match def.target {
            TargetRule::Enemy => Some(self.pick_enemy(i)?),
            TargetRule::LowestAlly => Some(lowest?),
            TargetRule::SelfOnly => Some(i),
            TargetRule::AllAllies | TargetRule::AllEnemies => None,
        })
    }

    fn execute(&mut self, i: usize, ability: &str, target: Option<usize>) {
        let def = self.ability_defs[ability].clone();
        let now = self.time;
        let haste = 1.0 + self.units[i].haste + self.units[i].buff_sum(Stat::Haste, None);
        self.units[i].mana -= def.mana;
        if def.cooldown > 0.0 {
            self.units[i].cooldowns.insert(def.id.clone(), now + def.cooldown / haste);
        }
        self.units[i].next_action = now + self.bal.gcd / haste;
        let u = &self.units[i];
        let crit = if self.rng.chance(u.crit + u.buff_sum(Stat::CritChance, None)) { self.bal.crit_mult } else { 1.0 };
        match def.kind {
            AbilityKind::Damage => {
                let targets = match def.target {
                    TargetRule::AllEnemies => self.enemies_alive(),
                    _ => target.into_iter().collect(),
                };
                for t in targets {
                    let u = &self.units[i];
                    let dmod = def.domain.map(|d| u.damage_mod.get(&d).copied().unwrap_or(0.0)).unwrap_or(0.0);
                    let vend = if u.vendetta.is_some() && u.vendetta == self.units[t].enemy_id {
                        self.bal.vendetta_damage
                    } else {
                        0.0
                    };
                    let amount =
                        def.power * u.power * (1.0 + dmod + u.buff_sum(Stat::Damage, def.domain) + vend) * crit;
                    self.units[i].target = Some(t);
                    self.hurt(t, amount, def.domain, Some(i), def.threat);
                }
            }
            AbilityKind::Heal => {
                let targets = match def.target {
                    TargetRule::AllAllies => self.party_fighting(),
                    _ => target.into_iter().collect(),
                };
                let amount = def.power * self.units[i].power * (1.0 + self.units[i].healing_mod) * crit;
                for t in targets {
                    self.heal(t, amount, i);
                }
            }
            AbilityKind::Taunt => {
                if let Some(t) = target {
                    let top = self.units[t].threat.values().copied().fold(0.0, f32::max);
                    self.units[t].threat.insert(i, top * self.bal.taunt_threat_bonus + 10.0);
                    self.units[t].target = Some(i);
                    let text = format!("{} taunts {}.", self.units[i].name, self.units[t].name);
                    self.event(EventKind::Info, text);
                }
            }
            AbilityKind::Interrupt => {
                if let Some(t) = target
                    && let Some(c) = self.units[t].cast.as_mut()
                {
                    c.interrupted = true;
                    self.units[i].interrupts += 1;
                    let text = format!("{} interrupts {}!", self.units[i].name, self.units[t].name);
                    self.event(EventKind::Info, text);
                }
            }
            AbilityKind::Shield => {
                if let Some(t) = target {
                    self.units[t].shield += def.power * self.units[i].power;
                }
            }
            AbilityKind::Buff => {
                let targets = match def.target {
                    TargetRule::AllAllies => self.party_fighting(),
                    _ => target.into_iter().collect(),
                };
                if let Some(m) = &def.buff {
                    for t in targets {
                        self.units[t].buffs.push(Buff {
                            stat: m.stat,
                            domain: m.domain,
                            value: m.value,
                            until: now + def.duration,
                        });
                    }
                }
                if def.major {
                    let text = format!("{} uses {}.", self.units[i].name, def.name);
                    self.event(EventKind::Info, text);
                }
            }
        }
    }

    fn enemy_act(&mut self, e: usize) {
        if self.units[e].cast.is_some() {
            return;
        }
        let party = self.party_fighting();
        let target = self.units[e]
            .threat
            .iter()
            .filter(|(p, _)| party.contains(p))
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(p, _)| *p)
            .or_else(|| {
                party.iter().copied().min_by(|a, b| {
                    dist(self.units[*a].pos, self.units[e].pos).total_cmp(&dist(self.units[*b].pos, self.units[e].pos))
                })
            });
        let Some(t) = target else { return };
        self.units[e].target = Some(t);
        let id = self.units[e].enemy_id.clone().unwrap();
        let range = self.enemy_defs[&id].range;
        if dist(self.units[e].pos, self.units[t].pos) > range {
            let tp = self.units[t].pos;
            self.move_toward(e, tp);
            return;
        }
        self.units[e].swing_timer -= self.bal.dt;
        if self.units[e].swing_timer <= 0.0 {
            self.units[e].swing_timer = self.units[e].swing;
            let domain = Some(self.units[e].enemy_domain);
            let dmg = self.units[e].enemy_damage
                * if self.enraged && self.units[e].boss { self.bal.enrage_mult } else { 1.0 };
            self.hurt(t, dmg, domain, Some(e), 0.0);
        }
    }
}

fn enemy_unit_from_def(d: &crate::content::EnemyDef, idx: usize, slot: usize) -> Unit {
    Unit {
        idx,
        side: Side::Enemy,
        char_id: None,
        enemy_id: Some(d.id.clone()),
        name: d.name.clone(),
        role: Role::Damage,
        level: d.level,
        boss: d.boss,
        undead: d.undead,
        hp: d.hp,
        max_hp: d.hp,
        mana: 0.0,
        max_mana: 0.0,
        shield: 0.0,
        power: 0.0,
        armor: d.armor,
        pos: [6.0 + slot as f32 * 1.5, 0.0],
        move_to: None,
        move_at: 0.0,
        state: UnitState::Fighting,
        target: None,
        next_action: 0.0,
        cooldowns: BTreeMap::new(),
        gambits: Vec::new(),
        abilities: Vec::new(),
        buffs: Vec::new(),
        damage_mod: BTreeMap::new(),
        resist: BTreeMap::new(),
        healing_mod: 0.0,
        mistake: 0.0,
        reaction: 0.0,
        flee: 0.0,
        crit: 0.0,
        haste: 0.0,
        mana_regen: 0.0,
        vendetta: None,
        pulls_early: false,
        swing: d.swing,
        swing_timer: d.swing,
        enemy_damage: d.damage,
        enemy_domain: d.domain,
        threat: BTreeMap::new(),
        ability_next: d.abilities.iter().map(|a| a.first_at).collect(),
        cast: None,
        damage_done: 0.0,
        healing_done: 0.0,
        mistakes: 0,
        interrupts: 0,
        downed_by: None,
    }
}

// ---------------------------------------------------------------------------------------------
// Aftermath

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BattleReport {
    pub outcome: Option<Outcome>,
    pub deaths: Vec<CharId>,
    pub saved_by_god: Vec<CharId>,
    pub injured: Vec<CharId>,
    pub boss_killed: Option<String>,
    pub bandages_used: u32,
    pub lines: Vec<String>,
}

/// Remove one effect granting CheatDeath; true if there was one.
fn consume_cheat_death(world: &mut World, content: &ContentDb, who: CharId) -> bool {
    let c = &mut world.chars[who];
    let pos = c.effects.iter().position(|e| {
        content
            .effects
            .get(&e.id)
            .is_some_and(|d| d.modifiers.iter().any(|m| m.stat == Stat::CheatDeath && m.value > 0.0))
    });
    match pos {
        Some(p) => {
            c.effects.remove(p);
            true
        }
        None => false,
    }
}

/// Apply a finished battle to the world. `place` names where it happened (for the log).
pub fn resolve(world: &mut World, content: &ContentDb, battle: &Battle, place: &str) -> BattleReport {
    let bal = &content.balance.combat;
    let mut rep = BattleReport { outcome: battle.outcome, ..Default::default() };
    let party: Vec<&Unit> = battle.party().collect();
    let ids: Vec<CharId> = party.iter().filter_map(|u| u.char_id).collect();
    let survivors: Vec<CharId> =
        party.iter().filter(|u| matches!(u.state, UnitState::Fighting)).filter_map(|u| u.char_id).collect();
    let victory = battle.outcome == Some(Outcome::Victory);

    // XP and deeds for kills.
    for &(killer, victim) in &battle.kills {
        let v = &battle.units[victim];
        if let Some(k) = battle.units[killer].char_id {
            crate::faith::deed(world, content, k, Deed::Kill, 1.0);
            if v.undead {
                crate::faith::deed(world, content, k, Deed::KillUndead, 1.0);
            }
        }
        for u in &party {
            if let (Some(c), true) = (u.char_id, u.state != UnitState::Fled) {
                let xp = crate::levels::kill_xp(&content.balance.levels, world.chars[c].level, v.level, v.boss);
                crate::levels::grant_xp(world, content, c, xp);
            }
        }
        if v.boss {
            rep.boss_killed = v.enemy_id.clone();
        }
    }
    for u in &party {
        let Some(c) = u.char_id else { continue };
        if u.healing_done > 0.0 {
            crate::faith::deed(world, content, c, Deed::Heal, (u.healing_done / 200.0).min(5.0));
        }
        if u.state == UnitState::Fled {
            crate::faith::deed(world, content, c, Deed::Retreat, 1.0);
        }
    }
    if let Some(p) = battle.puller.and_then(|p| battle.units[p].char_id) {
        crate::faith::deed(world, content, p, Deed::ChargeFirst, 1.0);
    }

    // Social fallout: blame, covering, rage-quits, fleeing.
    for &(blamer, blamed) in &battle.blames {
        let (a, b) = (battle.units[blamer].char_id.unwrap(), battle.units[blamed].char_id.unwrap());
        relations::change_opinion(world, content, a, b, -bal.blame_opinion);
        world.add_thought(content, b, th::BLAMED_ME, Some(a));
    }
    for &(coverer, covered) in &battle.covers {
        let (a, b) = (battle.units[coverer].char_id.unwrap(), battle.units[covered].char_id.unwrap());
        relations::change_opinion(world, content, b, a, bal.cover_opinion);
        world.add_thought(content, b, th::COVERED_FOR_ME, Some(a));
    }
    for &(quitter, cause) in &battle.rage_quits {
        let (a, b) = (battle.units[quitter].char_id.unwrap(), battle.units[cause].char_id.unwrap());
        relations::change_opinion(world, content, a, b, -15.0);
        let text = format!("{} rage-quit the fight in {place}, blaming {}.", world.name(a), world.name(b));
        world.log(LogCategory::Social, true, vec![a, b], text);
    }
    for u in party.iter().filter(|u| u.state == UnitState::Fled) {
        let f = u.char_id.unwrap();
        if battle.rage_quits.iter().any(|(q, _)| battle.units[*q].char_id == Some(f))
            || battle.outcome == Some(Outcome::Retreat)
        {
            continue;
        }
        world.add_thought(content, f, th::RAN_AWAY, None);
        for &o in ids.iter().filter(|&&o| o != f) {
            world.add_thought(content, o, th::LEFT_BEHIND, Some(f));
            relations::change_opinion(world, content, o, f, -8.0);
        }
    }

    // The downed: death rolls (worse on a wipe), miracles, injuries.
    let mut death_p =
        if battle.outcome == Some(Outcome::Wipe) { bal.wipe_death_chance } else { bal.death_chance_on_down };
    // The best medic still standing patches up the downed.
    if let Some((medic, level)) = crate::professions::best_medic(world, &survivors) {
        death_p *= 1.0 - level as f32 / 100.0 * content.balance.professions.medicine_death_reduction;
        if party.iter().any(|u| u.state == UnitState::Downed) {
            crate::professions::grant_xp(world, content, medic, "medicine", level, true);
        }
    }
    for u in party.iter().filter(|u| u.state == UnitState::Downed) {
        let c = u.char_id.unwrap();
        let mut p = death_p;
        if rep.bandages_used < battle.field_care {
            rep.bandages_used += 1;
            p *= content.balance.hall.bandage_death_mult;
        }
        if world.rng.chance(p) {
            if consume_cheat_death(world, content, c) {
                world.add_thought(content, c, th::CHEATED_DEATH, None);
                let god = world.chars[c].god.as_deref().map(|g| content.gods[g].name.clone()).unwrap_or("Fate".into());
                let text = format!(
                    "{} should have died in {place}, but {god} turned the killing blow aside.",
                    world.chars[c].full_name()
                );
                world.log(LogCategory::Faith, true, vec![c], text);
                rep.saved_by_god.push(c);
            } else {
                let killer = u.downed_by.clone();
                let cause = match killer.as_deref() {
                    Some(k) => format!("slain by {} in {place}", content.enemies[k].name),
                    None => format!("burned to death in {place}"),
                };
                let body = (battle.outcome == Some(Outcome::Wipe)).then_some(place);
                crate::life::kill(world, content, c, &cause, killer.as_deref(), body);
                rep.deaths.push(c);
                continue;
            }
        }
        world.add_thought(content, c, th::NEARLY_DIED, None);
        if world.rng.chance(bal.injury_chance_on_down) {
            crate::injury::injure_random(world, content, c, place);
            rep.injured.push(c);
        }
    }

    // Gear wears down; going down hurts it more.
    for u in &party {
        let Some(c) = u.char_id else { continue };
        if world.chars[c].is_alive() {
            let wear = if u.state == UnitState::Downed { content.balance.loot.durability_on_down } else { 0.0 };
            crate::items::wear(world, c, content.balance.loot.durability_per_fight + wear);
        }
    }

    // Victory, bonds and vengeance.
    let alive: Vec<CharId> = ids.iter().copied().filter(|&c| world.chars[c].is_alive()).collect();
    if victory {
        for &c in &alive {
            world.add_thought(content, c, th::VICTORY, None);
            crate::mood::restore_need(&mut world.chars[c], crate::content::Need::Recognition, bal.victory_recognition);
            if rep.boss_killed.is_some() {
                world.add_thought(content, c, th::DOWNED_BOSS, None);
                crate::faith::deed(world, content, c, Deed::KillBoss, 1.0);
                crate::mood::restore_need(&mut world.chars[c], crate::content::Need::Recognition, bal.boss_recognition);
            }
        }
        for &a in &survivors {
            for &b in &survivors {
                if a != b {
                    relations::edge(world, a, b).runs_together += 1;
                    relations::change_opinion(world, content, a, b, bal.bond_opinion);
                }
            }
        }
        if let Some(boss) = &rep.boss_killed {
            crate::storyteller::on_boss_kill(world, content, boss, &alive);
            for &c in &alive {
                if world.chars[c].vendetta.as_ref().is_some_and(|v| &v.enemy == boss) {
                    let v = world.chars[c].vendetta.take().unwrap();
                    world.add_thought(content, c, th::AVENGED, Some(v.victim));
                    let text = format!(
                        "{} avenged {} by bringing down {}.",
                        world.chars[c].full_name(),
                        world.name(v.victim),
                        content.enemies[boss].name
                    );
                    world.log(LogCategory::Combat, true, vec![c, v.victim], text);
                }
            }
        }
        // Loot and gold from the fallen enemies; bodies left here earlier come home.
        let looters: Vec<CharId> = alive.iter().copied().filter(|&c| world.chars[c].is_active()).collect();
        let mut drops = Vec::new();
        for &(_, victim) in &battle.kills {
            let Some(eid) = battle.units[victim].enemy_id.as_deref() else { continue };
            let (lo, hi) = content.enemies[eid].gold;
            world.gold += world.rng.range_i(lo, hi);
            drops.extend(crate::loot::roll_drops(world, content, eid, &looters, place));
        }
        if !drops.is_empty() {
            crate::loot::distribute(world, content, drops, &looters, place);
        }
        crate::loot::recover_bodies(world, content, place);
    } else if battle.outcome == Some(Outcome::Wipe) {
        for &c in &alive {
            world.add_thought(content, c, th::WIPED, None);
        }
        world.gold -= bal.wipe_repair_gold;
    }

    let outcome = match battle.outcome {
        Some(Outcome::Victory) => "victory",
        Some(Outcome::Wipe) => "wipe",
        _ => "retreat",
    };
    rep.lines.push(format!("{} in {place}: {outcome} after {:.0}s.", battle.encounter, battle.time));
    world.log(LogCategory::Combat, battle.outcome == Some(Outcome::Wipe), ids, rep.lines[0].clone());
    rep
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};
    use std::sync::Arc;

    fn guild(seed: u64, level: u32) -> Sim {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content, &NewGame { seed, level_range: (level, level), ..Default::default() });
        sim.world.auto_spec = true;
        for id in sim.world.active_ids() {
            if let Some(p) = sim.world.chars[id].preferred_spec.clone() {
                let _ = crate::specs::set_spec(&mut sim.world, &sim.content, id, &p, false);
            }
        }
        sim
    }

    /// A sensible 5-person party: a tank, a healer, three damage dealers.
    pub(crate) fn party_of(sim: &mut Sim, size: usize) -> Vec<CharId> {
        let ids = sim.world.active_ids();
        let role = |sim: &Sim, id: CharId| {
            let c = &sim.world.chars[id];
            c.spec.as_deref().and_then(|s| sim.content.classes[&c.class].spec(s)).map(|s| s.role)
        };
        let mut party = Vec::new();
        for want in [Role::Tank, Role::Healer] {
            if let Some(&id) = ids.iter().find(|&&id| role(sim, id) == Some(want) && !party.contains(&id)) {
                party.push(id);
            }
        }
        for &id in &ids {
            if party.len() >= size {
                break;
            }
            if !party.contains(&id) {
                party.push(id);
            }
        }
        party
    }

    #[test]
    fn battles_finish_deterministically() {
        let run = || {
            let mut sim = guild(21, 16);
            let party = party_of(&mut sim, 5);
            let enemies = vec!["forgemaster_ulgrin".to_string()];
            let mut b = Battle::new(&mut sim.world, &sim.content, "test", &party, &enemies, &Plan::default());
            b.run();
            (b.outcome, b.time, b.events.len())
        };
        let (a, b) = (run(), run());
        assert!(a.0.is_some());
        assert_eq!(a, b);
    }

    #[test]
    fn strong_party_beats_dungeon_boss_weak_party_does_not() {
        let mut wins_strong = 0;
        let mut wins_weak = 0;
        for seed in 0..6 {
            for (level, wins) in [(20, &mut wins_strong), (6, &mut wins_weak)] {
                let mut sim = guild(seed, level);
                let party = party_of(&mut sim, 5);
                let mut b = Battle::new(
                    &mut sim.world,
                    &sim.content,
                    "t",
                    &party,
                    &["forgemaster_ulgrin".into()],
                    &Plan::default(),
                );
                b.run();
                if b.outcome == Some(Outcome::Victory) {
                    *wins += 1;
                }
            }
        }
        assert!(wins_strong >= 5, "level-20 parties should usually win ({wins_strong}/6)");
        assert!(wins_weak <= 1, "level-6 parties should usually lose ({wins_weak}/6)");
    }

    #[test]
    fn interrupts_and_mistakes_happen() {
        let mut sim = guild(3, 22);
        let party = party_of(&mut sim, 10);
        let mut b = Battle::new(&mut sim.world, &sim.content, "raid", &party, &["ashmaw".into()], &Plan::default());
        b.run();
        let kinds: Vec<EventKind> = b.events.iter().map(|e| e.kind).collect();
        assert!(kinds.contains(&EventKind::Mechanic));
        assert!(b.party().map(|u| u.interrupts).sum::<u32>() > 0 || kinds.contains(&EventKind::Mistake));
    }

    #[test]
    fn resolve_applies_deaths_grief_and_vengeance() {
        let mut sim = guild(5, 8);
        let party = party_of(&mut sim, 5);
        // Give the first party member a sibling at home.
        let sib = crate::life::spawn_sibling(&mut sim.world, &sim.content, party[0], (8, 8));
        let mut b = Battle::new(&mut sim.world, &sim.content, "raid", &party, &["ashmaw".into()], &Plan::default());
        b.run();
        assert_eq!(b.outcome, Some(Outcome::Wipe));
        // Force party[0] to be downed by Ashmaw and make death certain.
        b.units[0].state = UnitState::Downed;
        b.units[0].downed_by = Some("ashmaw".into());
        let mut content = (*sim.content).clone();
        content.balance.combat.wipe_death_chance = 1.0;
        let rep = resolve(&mut sim.world, &content, &b, "the Furnace Lair");
        assert!(rep.deaths.contains(&party[0]));
        let s = &sim.world.chars[sib];
        assert!(s.thoughts.iter().any(|t| t.id == th::SIBLING_DIED));
        assert_eq!(s.vendetta.as_ref().map(|v| v.enemy.as_str()), Some("ashmaw"));
    }

    #[test]
    fn morrows_reprieve_cheats_death_once() {
        let mut sim = guild(6, 8);
        let party = party_of(&mut sim, 5);
        let hero = party[0];
        sim.world.add_effect(&sim.content, hero, "morrow_reprieve", None, 1.0);
        let mut b = Battle::new(&mut sim.world, &sim.content, "raid", &party, &["ashmaw".into()], &Plan::default());
        b.run();
        b.units[0].state = UnitState::Downed;
        let mut content = (*sim.content).clone();
        content.balance.combat.wipe_death_chance = 1.0;
        content.balance.combat.death_chance_on_down = 1.0;
        let rep = resolve(&mut sim.world, &content, &b, "the Furnace Lair");
        assert!(rep.saved_by_god.contains(&hero));
        assert!(sim.world.chars[hero].is_alive());
        assert!(!sim.world.chars[hero].has_effect("morrow_reprieve"));
    }
}
