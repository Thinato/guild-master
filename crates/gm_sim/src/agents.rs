//! People at home, minute by minute. Everyone has a position and a job; when a job ends they
//! pick the next one (urgent needs first, then the hour's schedule, then their work
//! priorities), walk there along a path, and do it. Needs drain every minute and refill only
//! while actually doing something (eating at the table, lying in bed...). Meals, chats and
//! hauling come out of this: diners pick seats as they arrive, free people near each other
//! strike up conversations, gatherers carry their haul to the storeroom.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::character::{CharId, LifeStatus};
use crate::content::{Activity, ContentDb, Need, TraitFlag};
use crate::ids::thought as th;
use crate::places::{Pose, Spot, Use, frac, has_flag, loose, mix, names, room_by_id, room_name, spots};
use crate::professions::{WorkDone, WorkPlan};
use crate::relations::{change_opinion, opinion, partner};
use crate::world::World;

pub const MINUTES_PER_HOUR: u32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Eat,
    Sleep,
    Recover,
    Sulk,
    Work,
    Haul,
    Pray,
    Train,
    Socialize,
    Relax,
    Stroll,
    Chat,
    Play,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub task: Task,
    /// What it counts as for needs and rooms.
    pub activity: Activity,
    /// The schedule hour type that started it (jobs bound to the schedule end when it changes).
    pub for_hour: Activity,
    pub at: (f32, f32),
    pub facing: (f32, f32),
    pub pose: Pose,
    /// Shown while walking there.
    pub going: String,
    /// Shown while doing it.
    pub text: String,
    pub arrived: bool,
    /// Minutes spent doing it (after arriving).
    pub minutes: u32,
    /// Ends after this many minutes of doing it.
    pub length: Option<u32>,
    pub restore_mult: f32,
    pub plan: Option<WorkPlan>,
    /// Meals: the table (room id, piece index); window seat; picking at the food.
    pub table: Option<(u32, usize)>,
    pub window: bool,
    pub picky: bool,
    pub partner: Option<CharId>,
}

impl Job {
    #[allow(clippy::too_many_arguments)]
    fn new(
        task: Task,
        activity: Activity,
        for_hour: Activity,
        at: (f32, f32),
        facing: (f32, f32),
        pose: Pose,
        going: impl Into<String>,
        text: impl Into<String>,
    ) -> Job {
        Job {
            task,
            activity,
            for_hour,
            at,
            facing,
            pose,
            going: going.into(),
            text: text.into(),
            arrived: false,
            minutes: 0,
            length: None,
            restore_mult: 1.0,
            plan: None,
            table: None,
            window: false,
            picky: false,
            partner: None,
        }
    }

    fn lasting(mut self, minutes: u32) -> Job {
        self.length = Some(minutes);
        self
    }

    fn at_spot(
        task: Task,
        activity: Activity,
        for_hour: Activity,
        s: &Spot,
        pose: Pose,
        going: &str,
        text: String,
    ) -> Job {
        Job::new(task, activity, for_hour, (s.x, s.y), s.facing, pose, going, text)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Agent {
    pub pos: (f32, f32),
    pub path: Vec<(f32, f32)>,
    pub job: Option<Job>,
    pub moving: bool,
    /// Gathered materials on the way to the storeroom.
    pub carrying: Vec<(String, u32)>,
    /// Minutes of work not yet credited (an hour of work is credited every 60).
    pub credit: u32,
}

/// Where people come and go: just outside the plot's south edge.
pub fn gate(content: &ContentDb) -> (f32, f32) {
    let (gw, gh) = content.hall_grid;
    (gw as f32 / 2.0, gh as f32 + 1.5)
}

fn need_def(content: &ContentDb, need: Need) -> (f32, f32) {
    content.balance.needs.iter().find(|n| n.need == need).map_or((0.3, 0.1), |n| (n.low, n.critical))
}

fn schedule(world: &World, content: &ContentDb) -> Activity {
    content.balance.schedule[(world.tick % 24) as usize]
}

fn near(a: (f32, f32), b: (f32, f32), d: f32) -> bool {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) <= d * d
}

fn dist2(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

/// Someone else is already using or heading to this spot.
fn reserved(world: &World, at: (f32, f32)) -> bool {
    world.agents.values().any(|a| a.job.as_ref().is_some_and(|j| near(j.at, at, 0.05)))
}

/// Nearest free spot of the given uses, in rooms serving `activity`.
fn free_spot(
    world: &World,
    content: &ContentDb,
    all: &[Spot],
    from: (f32, f32),
    activity: Activity,
    uses: &[Use],
) -> Option<Spot> {
    all.iter()
        .filter(|s| {
            uses.contains(&s.use_)
                && room_by_id(world, s.room).is_some_and(|r| r.def(content).activities.contains(&activity))
                && !reserved(world, (s.x, s.y))
        })
        .min_by(|a, b| {
            let (da, db) = (dist2(from, (a.x, a.y)), dist2(from, (b.x, b.y)));
            // prefer the use listed first
            let (ua, ub) = (uses.iter().position(|u| *u == a.use_), uses.iter().position(|u| *u == b.use_));
            ua.cmp(&ub).then(da.total_cmp(&db))
        })
        .cloned()
}

fn minute_of_day(world: &World) -> u64 {
    world.tick * MINUTES_PER_HOUR as u64 + world.minute as u64
}

// ---------------------------------------------------------------- choosing jobs

fn choose(world: &World, content: &ContentDb, id: CharId, a: &Agent) -> Job {
    let ch = &world.chars[id];
    let sched = schedule(world, content);
    if crate::injury::is_laid_up(world, content, id) {
        return bed_job(world, content, id, a, Task::Recover, sched);
    }
    if ch.activity == Activity::Sulking {
        let barracks = world.rooms.iter().find(|r| r.def(content).activities.contains(&Activity::Sleep));
        let at = loose(content, barracks, id, 17);
        return Job::new(
            Task::Sulk,
            Activity::Sulking,
            sched,
            at,
            (0.0, -1.0),
            Pose::Sit,
            "Stomping off",
            "Sulking alone",
        );
    }
    let (food, rest) = (ch.need(Need::Food), ch.need(Need::Rest));
    let (food_low, food_crit) = need_def(content, Need::Food);
    let (_, rest_crit) = need_def(content, Need::Rest);
    let bal = &content.balance.places;
    if food < food_crit || (food < food_low && sched != Activity::Sleep) {
        return eat_job(world, content, id, a, sched);
    }
    if rest < rest_crit {
        return bed_job(world, content, id, a, Task::Sleep, sched);
    }
    if !a.carrying.is_empty() && sched != Activity::Sleep {
        let n: u32 = a.carrying.iter().map(|(_, k)| k).sum();
        if n >= bal.haul_at || sched != Activity::Work {
            return haul_job(world, content, id, a, sched);
        }
    }
    match sched {
        Activity::Sleep => bed_job(world, content, id, a, Task::Sleep, sched),
        Activity::Eat if food < bal.meal_appetite => eat_job(world, content, id, a, sched),
        Activity::Work => work_job(world, content, id, a, sched),
        Activity::Train if ch.level < content.balance.levels.training_level_cap => {
            spot_job(world, content, id, a, Task::Train, sched)
        }
        _ => free_time(world, content, id, a, sched),
    }
}

/// Free hours (socializing, prayer, leisure) form one block: people do whatever they need
/// most, with a nudge toward what the schedule suggests for the hour.
fn is_free(sched: Activity) -> bool {
    matches!(sched, Activity::Socialize | Activity::Pray | Activity::Leisure | Activity::Train | Activity::Eat)
}

/// The need a free-time task serves.
fn serves(task: Task) -> Option<Need> {
    match task {
        Task::Pray => Some(Need::Faith),
        Task::Socialize | Task::Chat => Some(Need::Social),
        Task::Relax | Task::Stroll => Some(Need::Comfort),
        _ => None,
    }
}

fn free_time(world: &World, content: &ContentDb, id: CharId, a: &Agent, sched: Activity) -> Job {
    let ch = &world.chars[id];
    let nudge = content.balance.places.schedule_nudge;
    let hinted = |t: Task| match (t, sched) {
        (Task::Pray, Activity::Pray) | (Task::Socialize, Activity::Socialize) | (Task::Relax, Activity::Leisure) => {
            nudge
        }
        _ => 0.0,
    };
    let task = [Task::Pray, Task::Socialize, Task::Relax]
        .into_iter()
        .map(|t| (t, 1.0 - ch.need(serves(t).expect("free task")) + hinted(t)))
        .fold((Task::Relax, f32::MIN), |acc, (t, v)| if v > acc.1 { (t, v) } else { acc })
        .0;
    if task == Task::Relax
        && frac(mix(id.to_u64() ^ 0x5EED, world.tick), 0) < content.balance.places.leisure_outdoor_chance
    {
        return stroll_job(world, content, id, sched);
    }
    spot_job(world, content, id, a, task, sched)
}

fn bed_job(world: &World, content: &ContentDb, id: CharId, a: &Agent, task: Task, sched: Activity) -> Job {
    let activity = if task == Task::Sleep { Activity::Sleep } else { Activity::Recovering };
    let all = spots(world, content);
    match free_spot(world, content, &all, a.pos, activity, &[Use::Sleep]) {
        Some(s) => {
            let r = room_by_id(world, s.room).expect("spot room");
            let text = if task == Task::Sleep {
                format!("Asleep in the {}", room_name(content, r))
            } else {
                format!("Recovering in the {}", room_name(content, r))
            };
            let going = if task == Task::Sleep { "Heading to bed" } else { "Limping to a bed" };
            Job::at_spot(task, activity, sched, &s, Pose::Lie, going, text)
        }
        None => {
            let room = crate::hall::room_for(world, content, activity);
            let at = loose(content, room, id, 7);
            let mut j = Job::new(
                task,
                activity,
                sched,
                at,
                (0.0, 1.0),
                Pose::Lie,
                "Looking for a bed",
                "Sleeping on the floor: no free bed",
            );
            if room.is_some() && task == Task::Sleep {
                j.restore_mult = content.balance.places.floor_rest_mult;
                j.picky = true; // complains on arrival
            }
            j
        }
    }
}

fn spot_job(world: &World, content: &ContentDb, id: CharId, a: &Agent, task: Task, sched: Activity) -> Job {
    let all = spots(world, content);
    let activity = match task {
        Task::Pray => Activity::Pray,
        Task::Train => Activity::Train,
        Task::Socialize => Activity::Socialize,
        _ => Activity::Leisure,
    };
    let room = crate::hall::room_for(world, content, activity);
    let here = room.map(|r| room_name(content, r)).unwrap_or_else(|| "yard".into());
    let seat = |uses: &[Use]| free_spot(world, content, &all, a.pos, activity, uses);
    match task {
        Task::Pray => {
            let text = match world.chars[id].god.as_ref().map(|g| content.gods[g].name.clone()) {
                Some(g) => format!("Praying to {g}"),
                None => format!("Sitting quietly in the {here}"),
            };
            let going = format!("Off to the {here}");
            match seat(&[Use::Kneel]) {
                Some(s) => Job::at_spot(task, activity, sched, &s, Pose::Kneel, &going, text),
                None => match seat(&[Use::Seat]) {
                    Some(s) => Job::at_spot(task, activity, sched, &s, Pose::Sit, &going, text),
                    None => Job::new(
                        task,
                        activity,
                        sched,
                        loose(content, room, id, 3),
                        (0.0, -1.0),
                        Pose::Kneel,
                        going,
                        text,
                    ),
                },
            }
        }
        Task::Train => match seat(&[Use::Train]) {
            Some(s) => {
                Job::at_spot(task, activity, sched, &s, Pose::Fight, "Off to drill", "Drilling at the dummies".into())
            }
            None => {
                let at = loose(content, room, id, 5);
                Job::new(task, activity, sched, at, (1.0, 0.0), Pose::Fight, "Off to the yard", "Sparring in the yard")
            }
        },
        _ => {
            let uses: &[Use] = if task == Task::Relax { &[Use::Hearth, Use::Seat] } else { &[Use::Seat, Use::Hearth] };
            let text = if task == Task::Socialize {
                format!("Keeping company in the {here}")
            } else {
                format!("Relaxing in the {here}")
            };
            let going = format!("Wandering to the {here}");
            match seat(uses) {
                Some(s) if s.use_ == Use::Hearth => {
                    let t = format!("Warming up by the hearth in the {here}");
                    Job::at_spot(task, activity, sched, &s, Pose::Stand, &going, t)
                }
                Some(s) => Job::at_spot(task, activity, sched, &s, Pose::Sit, &going, text),
                None => {
                    Job::new(task, activity, sched, loose(content, room, id, 13), (0.0, 1.0), Pose::Stand, going, text)
                }
            }
        }
    }
}

fn stroll_job(world: &World, content: &ContentDb, id: CharId, sched: Activity) -> Job {
    let h = mix(id.to_u64(), minute_of_day(world));
    let len = content.balance.places.stroll_minutes;
    let Some(site) = (!content.wilds.is_empty()).then(|| &content.wilds[(h % content.wilds.len() as u64) as usize])
    else {
        let at = loose(content, None, id, h);
        return Job::new(
            Task::Stroll,
            Activity::Leisure,
            sched,
            at,
            (0.0, 1.0),
            Pose::Stand,
            "Taking a walk",
            "Taking a walk",
        )
        .lasting(len);
    };
    let at = (site.pos.0 + frac(h, 8) * 5.0 - 2.5, site.pos.1 + frac(h, 28) * 5.0 - 2.5);
    let text = format!("Strolling by the {}", site.name.to_lowercase());
    Job::new(Task::Stroll, Activity::Leisure, sched, at, (0.0, 1.0), Pose::Stand, "Out for a walk", text).lasting(len)
}

fn work_job(world: &World, content: &ContentDb, id: CharId, a: &Agent, sched: Activity) -> Job {
    let plan = crate::professions::plan_work(world, content, id);
    let all = spots(world, content);
    let station = |prof: &str| {
        all.iter()
            .filter(|s| s.use_ == Use::Work && s.professions.iter().any(|p| p == prof) && !reserved(world, (s.x, s.y)))
            .min_by(|x, y| dist2(a.pos, (x.x, x.y)).total_cmp(&dist2(a.pos, (y.x, y.y))))
            .cloned()
    };
    let w = Activity::Work;
    let mut job = match &plan {
        WorkPlan::Craft(r) => {
            let def = &content.recipes[r];
            let text = format!("Making {}", def.name);
            match station(&def.profession) {
                Some(s) => Job::at_spot(Task::Work, w, sched, &s, Pose::Work, "Off to work", text),
                None => Job::new(
                    Task::Work,
                    w,
                    sched,
                    loose(content, None, id, 23),
                    (0.0, -1.0),
                    Pose::Work,
                    "Off to work",
                    text,
                ),
            }
        }
        WorkPlan::Repair => {
            let text = "Repairing the guild's gear";
            match station("blacksmithing") {
                Some(s) => Job::at_spot(Task::Work, w, sched, &s, Pose::Work, "Off to the forge", text.into()),
                None => Job::new(
                    Task::Work,
                    w,
                    sched,
                    loose(content, None, id, 29),
                    (0.0, -1.0),
                    Pose::Work,
                    "Off to work",
                    text,
                ),
            }
        }
        WorkPlan::Gather(site) => {
            let s = &content.wilds[*site];
            let h = mix(id.to_u64(), *site as u64);
            let at = (s.pos.0 + frac(h, 4) * 3.0 - 1.5, s.pos.1 + frac(h, 24) * 3.0 - 1.5);
            let going = format!("Heading out to the {}", s.name.to_lowercase());
            Job::new(
                Task::Work,
                w,
                sched,
                at,
                (0.0, 1.0),
                Pose::Gather,
                going,
                format!("{} at the {}", s.verb, s.name.to_lowercase()),
            )
        }
        WorkPlan::Chores => {
            let store = world.rooms.iter().find(|r| r.tier_def(content).capacity > 0);
            let at = loose(content, store, id, minute_of_day(world) / 30);
            Job::new(Task::Work, w, sched, at, (0.0, 1.0), Pose::Work, "Off to do chores", "Doing chores")
                .lasting(content.balance.places.chore_minutes)
        }
    };
    job.plan = Some(plan);
    job
}

fn haul_job(world: &World, content: &ContentDb, id: CharId, a: &Agent, sched: Activity) -> Job {
    let store = world.rooms.iter().find(|r| r.tier_def(content).capacity > 0);
    let what = a
        .carrying
        .iter()
        .map(|(m, k)| format!("{k} {}", content.materials[m].name.to_lowercase()))
        .collect::<Vec<_>>()
        .join(", ");
    let at = loose(content, store, id, 31);
    Job::new(
        Task::Haul,
        Activity::Work,
        sched,
        at,
        (0.0, -1.0),
        Pose::Work,
        format!("Carrying {what} to the storeroom"),
        format!("Storing {what}"),
    )
    .lasting(content.balance.places.haul_minutes)
}

/// Meals: pick the best free seat now (company they like, a window if they want one,
/// solitude for loners), counting everyone already eating or heading to each table.
fn eat_job(world: &World, content: &ContentDb, id: CharId, a: &Agent, sched: Activity) -> Job {
    let bal = &content.balance.places;
    let social = &content.balance.social;
    let wants_window = has_flag(world, content, id, TraitFlag::WantsWindowSeat);
    let loner = has_flag(world, content, id, TraitFlag::Loner);
    let len = bal.meal_minutes;
    let all = spots(world, content);
    let best = all
        .iter()
        .filter(|s| {
            s.use_ == Use::Seat
                && room_by_id(world, s.room).is_some_and(|r| r.def(content).activities.contains(&Activity::Eat))
                && !reserved(world, (s.x, s.y))
        })
        .map(|s| {
            let mates = diners_at(world, (s.room, s.piece), id);
            let mut score: f32 = mates
                .iter()
                .map(|&m| {
                    // Loners keep to themselves, and others leave them be unless they're friends.
                    let mate_loner = has_flag(world, content, m, TraitFlag::Loner)
                        && opinion(world, id, m) < social.friend_threshold;
                    if loner || mate_loner {
                        -bal.loner_crowd_penalty
                    } else {
                        opinion(world, id, m) / 100.0 * bal.company_weight
                    }
                })
                .sum();
            if wants_window && s.window {
                score += bal.window_weight;
            }
            // a short walk breaks ties
            score -= dist2(a.pos, (s.x, s.y)).sqrt() * 0.001;
            (s, score)
        })
        .fold(None::<(&Spot, f32)>, |acc, (s, sc)| match acc {
            Some((_, best)) if best >= sc => acc,
            _ => Some((s, sc)),
        });
    let going = if sched == Activity::Eat { "Heading to the table" } else { "Off to find something to eat" };
    match best {
        Some((s, _)) => {
            let mut j = Job::at_spot(Task::Eat, Activity::Eat, sched, s, Pose::Sit, going, String::new()).lasting(len);
            j.table = Some((s.room, s.piece));
            j.window = s.window;
            j
        }
        None => {
            let room = crate::hall::room_for(world, content, Activity::Eat);
            let at = loose(content, room, id, 11);
            let mut j =
                Job::new(Task::Eat, Activity::Eat, sched, at, (0.0, -1.0), Pose::Stand, going, "Eating standing up")
                    .lasting(len);
            if room.is_some() {
                j.restore_mult = bal.upset_eat_mult;
                j.picky = true;
            }
            j
        }
    }
}

/// Others eating (or about to) at a table.
fn diners_at(world: &World, table: (u32, usize), except: CharId) -> Vec<CharId> {
    world
        .agents
        .iter()
        .filter(|(id, a)| {
            **id != except && a.job.as_ref().is_some_and(|j| j.task == Task::Eat && j.table == Some(table))
        })
        .map(|(id, _)| *id)
        .collect()
}

/// Sitting down to eat: react to who's at the table and where it is.
fn sit_down(world: &mut World, content: &ContentDb, id: CharId, job: &mut Job) {
    let bal = content.balance.places.clone();
    let social = content.balance.social.clone();
    let Some(table) = job.table else {
        if job.picky {
            world.add_thought(content, id, th::ATE_STANDING, None);
        }
        return;
    };
    let mates = diners_at(world, table, id);
    let eating: Vec<CharId> = world
        .agents
        .iter()
        .filter(|(o, a)| **o != id && a.job.as_ref().is_some_and(|j| j.task == Task::Eat))
        .map(|(o, _)| *o)
        .collect();
    let favorite = partner(world, id).filter(|p| eating.contains(p)).or_else(|| {
        eating
            .iter()
            .copied()
            .filter(|&o| opinion(world, id, o) >= social.friend_threshold)
            .max_by(|&a, &b| opinion(world, id, a).total_cmp(&opinion(world, id, b)))
    });
    let mut upset = false;
    if let Some(f) = favorite {
        if mates.contains(&f) {
            world.add_thought(content, id, th::DINED_WITH, Some(f));
        } else {
            world.add_thought(content, id, th::COULDNT_SIT_WITH, Some(f));
            upset = true;
        }
    }
    if has_flag(world, content, id, TraitFlag::WantsWindowSeat) {
        if job.window {
            world.add_thought(content, id, th::WINDOW_SEAT, None);
        } else {
            world.add_thought(content, id, th::NO_WINDOW_SEAT, None);
            upset = true;
        }
    }
    let rival = mates
        .iter()
        .copied()
        .filter(|&m| opinion(world, id, m) <= social.rival_threshold)
        .min_by(|&a, &b| opinion(world, id, a).total_cmp(&opinion(world, id, b)));
    if let Some(r) = rival {
        world.add_thought(content, id, th::ATE_BESIDE_RIVAL, Some(r));
        upset = true;
    }
    if has_flag(world, content, id, TraitFlag::Loner) {
        if mates.is_empty() {
            world.add_thought(content, id, th::ATE_IN_PEACE, None);
        } else {
            world.add_thought(content, id, th::CROWDED_TABLE, None);
            upset = true;
        }
    }
    for &m in &mates {
        if opinion(world, id, m) > social.rival_threshold {
            change_opinion(world, content, id, m, bal.table_chat_opinion);
        }
    }
    // Picking at the food, unless hunger wins.
    let (food_low, _) = need_def(content, Need::Food);
    let hungry = world.chars[id].need(Need::Food) < food_low;
    job.picky = upset && !hungry;
    job.restore_mult = if job.picky { bal.upset_eat_mult } else { 1.0 };
}

/// What someone is doing, in words (meals name the company at the table as it changes).
pub fn describe(world: &World, id: CharId) -> Option<String> {
    let a = world.agents.get(&id)?;
    let j = a.job.as_ref()?;
    if !j.arrived {
        return Some(j.going.clone());
    }
    if j.task != Task::Eat || j.table.is_none() {
        return Some(j.text.clone());
    }
    let mates = company(world, id);
    let mut text =
        if mates.is_empty() { "Eating alone".to_string() } else { format!("Eating with {}", names(world, &mates)) };
    if j.window {
        text.push_str(" by the window");
    }
    if j.picky {
        text.push_str(", picking at the food");
    }
    Some(text)
}

/// Who someone is with right now: tablemates who have sat down, or a chat partner.
pub fn company(world: &World, id: CharId) -> Vec<CharId> {
    let Some(j) = world.agents.get(&id).and_then(|a| a.job.as_ref()) else { return Vec::new() };
    if let Some(p) = j.partner {
        return vec![p];
    }
    match j.table {
        Some(t) if j.task == Task::Eat && j.arrived => diners_at(world, t, id)
            .into_iter()
            .filter(|o| world.agents[o].job.as_ref().is_some_and(|j| j.arrived))
            .collect(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- the minute

/// Does the current job need replacing?
fn done(world: &World, content: &ContentDb, id: CharId, a: &Agent) -> bool {
    let Some(j) = &a.job else { return true };
    if j.length.is_some_and(|l| j.minutes >= l) {
        return true;
    }
    let ch = &world.chars[id];
    if crate::injury::is_laid_up(world, content, id) != (j.task == Task::Recover)
        || (ch.activity == Activity::Sulking) != (j.task == Task::Sulk)
    {
        return true;
    }
    if matches!(j.task, Task::Recover | Task::Sulk) {
        return false;
    }
    let (food, rest) = (ch.need(Need::Food), ch.need(Need::Rest));
    if food < need_def(content, Need::Food).1 && j.task != Task::Eat {
        return true;
    }
    if rest < need_def(content, Need::Rest).1 && !matches!(j.task, Task::Sleep | Task::Eat) {
        return true;
    }
    let sched = schedule(world, content);
    match j.task {
        Task::Eat | Task::Chat | Task::Haul => false,
        Task::Sleep => {
            sched != Activity::Sleep && (rest >= content.balance.places.wake_rest || j.for_hour != Activity::Sleep)
        }
        // Free-time tasks last through the free block, until the need they serve is met.
        Task::Pray | Task::Socialize | Task::Relax | Task::Stroll if is_free(j.for_hour) => {
            !is_free(sched)
                || (j.minutes >= content.balance.places.free_min_minutes
                    && serves(j.task).is_some_and(|n| ch.need(n) >= 0.98))
        }
        _ => j.for_hour != sched,
    }
}

fn set_job(nav: &crate::nav::Nav, a: &mut Agent, job: Job) {
    a.path = if near(a.pos, job.at, 0.05) { Vec::new() } else { nav.path(a.pos, job.at) };
    a.job = Some(job);
}

fn walk(content: &ContentDb, a: &mut Agent) {
    let mut budget = content.balance.places.walk_speed;
    let start = a.pos;
    while budget > 0.0 && !a.path.is_empty() {
        let to = a.path[0];
        let d = dist2(a.pos, to).sqrt();
        if d <= budget {
            a.pos = to;
            budget -= d;
            a.path.remove(0);
        } else {
            a.pos = (a.pos.0 + (to.0 - a.pos.0) / d * budget, a.pos.1 + (to.1 - a.pos.1) / d * budget);
            budget = 0.0;
        }
    }
    a.moving = dist2(start, a.pos) > 1e-6;
}

fn restore(world: &mut World, content: &ContentDb, id: CharId, job: &Job) {
    let room = crate::hall::restore_mult(world, content, job.activity);
    let Some(restores) = content.balance.activity_restores.get(&job.activity) else { return };
    let c = &mut world.chars[id];
    for (need, amount) in restores {
        let v = c.needs.entry(*need).or_insert(1.0);
        *v = (*v + amount * room * job.restore_mult / MINUTES_PER_HOUR as f32).min(1.0);
    }
}

/// A minute of doing the job (after arriving).
fn work_minute(world: &mut World, content: &ContentDb, id: CharId, a: &mut Agent) {
    let Some(mut job) = a.job.take() else { return };
    job.minutes += 1;
    restore(world, content, id, &job);
    let per_min = 1.0 / MINUTES_PER_HOUR as f32;
    match job.task {
        Task::Work => {
            a.credit += 1;
            if a.credit >= MINUTES_PER_HOUR {
                a.credit -= MINUTES_PER_HOUR;
                let done = crate::professions::work_hour(world, content, id);
                let still = match (&done, &job.plan) {
                    (WorkDone::Crafting { recipe, finished }, Some(WorkPlan::Craft(r))) => {
                        if *finished {
                            job.text = format!("Finished: {}", content.recipes[recipe].name);
                        }
                        recipe == r && !finished
                    }
                    (WorkDone::Repairing, Some(WorkPlan::Repair)) => true,
                    (WorkDone::Gathering { site, yields }, Some(WorkPlan::Gather(s))) => {
                        let wild = &content.wilds[*site];
                        let mut text = format!("{} at the {}", wild.verb, wild.name.to_lowercase());
                        // Pick the haul back up from the stockpile: it is carried home.
                        for (m, k) in yields {
                            if let Some(v) = world.stockpile.get_mut(m) {
                                *v = v.saturating_sub(*k);
                            }
                            match a.carrying.iter_mut().find(|(c, _)| c == m) {
                                Some(c) => c.1 += k,
                                None => a.carrying.push((m.clone(), *k)),
                            }
                        }
                        if !yields.is_empty() {
                            let got: Vec<String> = yields
                                .iter()
                                .map(|(m, k)| format!("{k} {}", content.materials[m].name.to_lowercase()))
                                .collect();
                            text.push_str(&format!(": {}", got.join(", ")));
                        }
                        job.text = text;
                        let n: u32 = a.carrying.iter().map(|(_, k)| k).sum();
                        site == s && n < content.balance.places.haul_at
                    }
                    (WorkDone::Chores, Some(WorkPlan::Chores)) => true,
                    _ => false,
                };
                if !still {
                    job.length = Some(job.minutes);
                }
            }
        }
        Task::Haul if job.length.is_some_and(|l| job.minutes >= l) => deposit(world, a),
        Task::Pray => {
            let temple = crate::hall::restore_mult(world, content, Activity::Pray);
            crate::faith::deed(world, content, id, crate::content::Deed::Pray, temple * per_min);
        }
        Task::Train if world.chars[id].level < content.balance.levels.training_level_cap => {
            let yard = crate::hall::restore_mult(world, content, Activity::Train);
            crate::levels::grant_xp(world, content, id, content.balance.levels.training_xp_per_hour * yard * per_min);
        }
        _ => {}
    }
    a.job = Some(job);
}

fn arrive(world: &mut World, content: &ContentDb, id: CharId, a: &mut Agent) {
    let Some(mut job) = a.job.take() else { return };
    job.arrived = true;
    match job.task {
        Task::Eat => sit_down(world, content, id, &mut job),
        Task::Sleep if job.picky => world.add_thought(content, id, th::SLEPT_ON_FLOOR, None),
        _ => {}
    }
    a.job = Some(job);
}

fn deposit(world: &mut World, a: &mut Agent) {
    for (m, k) in a.carrying.drain(..) {
        *world.stockpile.entry(m).or_default() += k;
    }
}

/// The party leaves: drop what they carry in the storeroom and take them off the map.
pub fn leave(world: &mut World, id: CharId) {
    if let Some(mut a) = world.agents.remove(&id) {
        deposit(world, &mut a);
    }
}

fn spawn(content: &ContentDb, id: CharId) -> Agent {
    let g = gate(content);
    let h = mix(id.to_u64(), 77);
    Agent { pos: (g.0 + frac(h, 0) * 4.0 - 2.0, g.1 + frac(h, 20)), ..Agent::default() }
}

/// Everyone at home lives one minute.
pub fn step(world: &mut World, content: &ContentDb) {
    if world.agents.is_empty() {
        settle(world, content); // a new game or an older save
    }
    let nav = crate::nav::nav(world, content);
    let home = world.ids_where(|c| c.is_active() && c.activity != Activity::Expedition);
    for &id in &home {
        let mut a = world.agents.remove(&id).unwrap_or_else(|| spawn(content, id));
        {
            let c = &mut world.chars[id];
            for def in &content.balance.needs {
                let v = c.needs.entry(def.need).or_insert(1.0);
                *v = (*v - def.decay / MINUTES_PER_HOUR as f32).max(0.0);
            }
        }
        if done(world, content, id, &a) {
            if let Some(j) = &a.job
                && j.task == Task::Haul
            {
                deposit(world, &mut a);
            }
            let job = choose(world, content, id, &a);
            set_job(&nav, &mut a, job);
        }
        if let Some(j) = &a.job {
            world.chars[id].activity = j.activity;
        }
        walk(content, &mut a);
        if a.path.is_empty() && a.job.as_ref().is_some_and(|j| !j.arrived) {
            arrive(world, content, id, &mut a);
        }
        if a.job.as_ref().is_some_and(|j| j.arrived) {
            work_minute(world, content, id, &mut a);
        }
        world.agents.insert(id, a);
    }
    children(world, content, &nav);
    chats(world, content);
    world.agents.retain(|id, _| {
        world
            .chars
            .get(*id)
            .is_some_and(|c| (c.is_active() && c.activity != Activity::Expedition) || c.status == LifeStatus::Child)
    });
}

/// Children play in the nursery by day and sleep in a crib at night.
fn children(world: &mut World, content: &ContentDb, nav: &crate::nav::Nav) {
    for id in world.ids_where(|c| c.status == LifeStatus::Child) {
        let mut a = world.agents.remove(&id).unwrap_or_else(|| spawn(content, id));
        let night = schedule(world, content) == Activity::Sleep;
        let stale = match &a.job {
            None => true,
            Some(j) => j.length.is_some_and(|l| j.minutes >= l) || (j.pose == Pose::Lie) != night,
        };
        if stale {
            let all = spots(world, content);
            let nursery = world.rooms.iter().find(|r| r.kind == "nursery");
            let crib = all.iter().find(|s| s.use_ == Use::Child && !reserved(world, (s.x, s.y))).cloned();
            let job = match crib {
                Some(s) if night => Job::at_spot(
                    Task::Sleep,
                    Activity::Sleep,
                    Activity::Sleep,
                    &s,
                    Pose::Lie,
                    "Toddling to bed",
                    "Asleep in the nursery".into(),
                ),
                _ if night => {
                    let at = loose(content, nursery, id, 3);
                    Job::new(
                        Task::Sleep,
                        Activity::Sleep,
                        Activity::Sleep,
                        at,
                        (0.0, 1.0),
                        Pose::Lie,
                        "Toddling to bed",
                        "Asleep",
                    )
                }
                _ => {
                    let at = loose(content, nursery, id, minute_of_day(world) / 20);
                    let text = if nursery.is_some() { "Playing in the nursery" } else { "Playing" };
                    Job::new(
                        Task::Play,
                        Activity::Leisure,
                        Activity::Leisure,
                        at,
                        (0.0, 1.0),
                        Pose::Stand,
                        "Running about",
                        text,
                    )
                    .lasting(20)
                }
            };
            set_job(nav, &mut a, job);
        }
        walk(content, &mut a);
        if let Some(j) = a.job.as_mut() {
            if a.path.is_empty() {
                j.arrived = true;
            }
            if j.arrived {
                j.minutes += 1;
            }
        }
        world.agents.insert(id, a);
    }
}

/// Free people near each other strike up conversations (or arguments).
fn chats(world: &mut World, content: &ContentDb) {
    let bal = content.balance.places.clone();
    let p = content.balance.social.interaction_chance / MINUTES_PER_HOUR as f32;
    let free = |world: &World| -> Vec<CharId> {
        world
            .agents
            .iter()
            .filter(|(id, a)| {
                world.chars[**id].is_active()
                    && a.job
                        .as_ref()
                        .is_some_and(|j| j.arrived && matches!(j.task, Task::Socialize | Task::Relax | Task::Stroll))
            })
            .map(|(id, _)| *id)
            .collect()
    };
    for a in free(world) {
        if !world.rng.chance(p) {
            continue;
        }
        let here = world.agents[&a].pos;
        let others: Vec<CharId> =
            free(world).into_iter().filter(|&b| b != a && near(world.agents[&b].pos, here, bal.chat_radius)).collect();
        if others.is_empty() {
            continue;
        }
        let weights: Vec<f32> = others.iter().map(|&b| (opinion(world, a, b) + 120.0).max(5.0)).collect();
        let Some(i) = world.rng.weighted(&weights) else { continue };
        let b = others[i];
        crate::social::interact(world, content, a, b);
    }
}

/// Two people talk (or argue): the second walks over to the first. Called by `social`.
pub fn start_chat(world: &mut World, content: &ContentDb, a: CharId, b: CharId, verb: &str) {
    let (Some(pa), Some(pb)) = (world.agents.get(&a).map(|x| x.pos), world.agents.get(&b).map(|x| x.pos)) else {
        return;
    };
    let nav = crate::nav::nav(world, content);
    let len = content.balance.places.chat_minutes;
    let side = if pb.0 >= pa.0 { 0.8 } else { -0.8 };
    let (na, nb) = (world.name(a), world.name(b));
    for (who, other, at, facing, name) in [(a, b, pa, (side, 0.0), nb), (b, a, (pa.0 + side, pa.1), (-side, 0.0), na)] {
        let sched = schedule(world, content);
        let pose = world.agents[&who].job.as_ref().map_or(Pose::Stand, |j| if who == a { j.pose } else { Pose::Stand });
        let pose = if pose == Pose::Sit && who == a { Pose::Sit } else { Pose::Stand };
        let mut job = Job::new(
            Task::Chat,
            Activity::Socialize,
            sched,
            at,
            facing,
            pose,
            format!("Going over to {name}"),
            format!("{verb} with {name}"),
        )
        .lasting(len);
        job.partner = Some(other);
        let mut ag = world.agents.remove(&who).expect("agent");
        set_job(&nav, &mut ag, job);
        if ag.path.is_empty() {
            ag.job.as_mut().expect("job").arrived = true;
        }
        world.agents.insert(who, ag);
    }
}

/// Once an hour: the room each person is using colours their mood (impressive hall,
/// cramped barracks...).
pub fn hourly(world: &mut World, content: &ContentDb) {
    let ids: Vec<(CharId, Activity)> = world
        .agents
        .iter()
        .filter_map(|(id, a)| a.job.as_ref().filter(|j| j.arrived).map(|j| (*id, j.activity)))
        .collect();
    for (id, activity) in ids {
        if world.chars[id].is_active()
            && content.balance.activity_restores.contains_key(&activity)
            && let Some(t) = crate::hall::activity_thought(world, content, activity)
        {
            world.add_thought(content, id, &t, None);
        }
    }
}

/// A new game (or a load): put everyone straight where they'd be now, already settled in.
pub fn settle(world: &mut World, content: &ContentDb) {
    for id in world.ids_where(|c| c.is_active() && c.activity != Activity::Expedition) {
        let mut a = spawn(content, id);
        let mut job = choose(world, content, id, &a);
        a.pos = job.at;
        job.arrived = true;
        a.job = Some(job);
        world.chars[id].activity = a.job.as_ref().expect("job").activity;
        world.agents.insert(id, a);
    }
}

/// Everyone's current position, for tests and tools.
pub fn positions(world: &World) -> BTreeMap<CharId, (f32, f32)> {
    world.agents.iter().map(|(id, a)| (*id, a.pos)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{NewGame, Sim};

    fn sim(seed: u64) -> Sim {
        Sim::new(ContentDb::builtin().into(), &NewGame { seed, ..NewGame::default() })
    }

    fn run_to(s: &mut Sim, hour: u64, minute: u32) {
        while !(s.world.tick % 24 == hour && s.world.minute == minute) {
            s.step_minute();
        }
    }

    #[test]
    fn people_walk_to_breakfast_and_arrive_at_different_times() {
        let mut s = sim(5);
        run_to(&mut s, 6, 59);
        let before = positions(&s.world);
        s.step_minute(); // 7:00, breakfast
        s.step_minute();
        let moving = s.world.agents.values().filter(|a| a.moving).count();
        assert!(moving >= 6, "only {moving} on the move at breakfast");
        // Nobody teleports: one minute moves you at most walk_speed.
        let speed = s.content.balance.places.walk_speed;
        for (id, p) in &positions(&s.world) {
            if let Some(b) = before.get(id) {
                assert!(dist2(*p, *b).sqrt() <= speed * 2.0 + 1e-3, "{} jumped", s.world.name(*id));
            }
        }
        let diners: Vec<CharId> = s
            .world
            .agents
            .iter()
            .filter(|(_, a)| a.job.as_ref().is_some_and(|j| j.task == Task::Eat))
            .map(|(id, _)| *id)
            .collect();
        assert!(diners.len() >= 5, "{} heading to breakfast", diners.len());
        let mut arrivals = Vec::new();
        for m in 0..40 {
            s.step_minute();
            for id in &diners {
                if s.world.agents[id].job.as_ref().is_some_and(|j| j.task == Task::Eat && j.arrived && j.minutes == 1) {
                    arrivals.push(m);
                }
            }
        }
        assert_eq!(arrivals.len(), diners.len(), "everyone heading to breakfast sits down");
        assert!(arrivals.iter().min() != arrivals.iter().max(), "they arrive at different times");
        // Nobody shares a seat.
        let mut at: Vec<(i32, i32)> = s
            .world
            .agents
            .values()
            .filter_map(|a| a.job.as_ref().map(|j| j.at))
            .map(|(x, y)| ((x * 100.0) as i32, (y * 100.0) as i32))
            .collect();
        let n = at.len();
        at.sort();
        at.dedup();
        assert_eq!(at.len(), n);
    }

    #[test]
    fn window_lovers_react_to_their_seat_and_friends_want_to_sit_together() {
        let mut s = sim(9);
        let content = s.content.clone();
        let ids = s.world.active_ids();
        let (a, b) = (ids[0], ids[1]);
        s.world.chars[a].traits.push("daydreamer".into());
        change_opinion(&mut s.world, &content, a, b, 90.0);
        run_to(&mut s, 6, 50);
        for id in [a, b] {
            s.world.chars[id].needs.insert(Need::Food, 0.5); // both hungry for breakfast
        }
        run_to(&mut s, 7, 50);
        let t = &s.world.chars[a].thoughts;
        assert!(t.iter().any(|t| t.id == th::WINDOW_SEAT || t.id == th::NO_WINDOW_SEAT), "{t:?}");
        assert!(t.iter().any(|t| (t.id == th::DINED_WITH || t.id == th::COULDNT_SIT_WITH) && t.other == Some(b)));
    }

    #[test]
    fn too_few_beds_means_the_floor() {
        let mut s = Sim::new(ContentDb::builtin().into(), &NewGame { seed: 3, guild_size: 18, ..NewGame::default() });
        run_to(&mut s, 2, 0);
        let floor = s
            .world
            .active_ids()
            .iter()
            .filter(|id| s.world.agents[id].job.as_ref().is_some_and(|j| j.task == Task::Sleep && j.restore_mult < 1.0))
            .count();
        assert!(floor >= 4, "beds are 14, guild is 18: {floor} on the floor");
    }

    #[test]
    fn gatherers_carry_their_haul_home() {
        let mut s = sim(5);
        let mut carried = false;
        let mut stored = false;
        for _ in 0..(3 * 24 * 60) {
            s.step_minute();
            for a in s.world.agents.values() {
                carried |= !a.carrying.is_empty();
                stored |= a.job.as_ref().is_some_and(|j| j.task == Task::Haul && j.arrived);
            }
        }
        assert!(carried && stored, "carried {carried}, stored {stored}");
    }

    #[test]
    fn free_time_brings_conversations() {
        let mut s = sim(5);
        let mut chats = 0;
        for _ in 0..(2 * 24 * 60) {
            s.step_minute();
            chats += s
                .world
                .agents
                .values()
                .filter(|a| a.job.as_ref().is_some_and(|j| j.task == Task::Chat && j.minutes == 1))
                .count();
        }
        assert!(chats >= 4, "{chats} chat starts in two days");
    }
}
