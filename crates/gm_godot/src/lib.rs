//! Godot bridge for Guild Master. No game rules here: commands go in as JSON, snapshots come
//! out as JSON, and the boundary is crossed once per frame, not per entity.

use std::sync::Arc;

use std::path::{Path, PathBuf};

use gm_sim::save::SaveMode;
use gm_sim::{Command, ContentDb, NewGame, Sim};
use godot::prelude::*;

struct GuildMasterExtension;

#[gdextension]
unsafe impl ExtensionLibrary for GuildMasterExtension {}

/// The simulation, owned by Godot. Create with `GuildSim.new()`, then `new_game(...)`.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
pub struct GuildSim {
    sim: Option<Sim>,
}

#[godot_api]
impl GuildSim {
    /// Start a new game. `mod_roots` are folders whose subfolders are mods (loaded in name
    /// order). Returns an error message, or "" on success.
    #[func]
    fn new_game(
        &mut self,
        seed: i64,
        storyteller: GString,
        guild_name: GString,
        commitment: bool,
        mod_roots: PackedStringArray,
    ) -> GString {
        let content = match load_content(&mod_roots) {
            Ok(c) => Arc::new(c),
            Err(e) => return GString::from(e.as_str()),
        };
        let opts = NewGame {
            seed: seed as u64,
            storyteller: storyteller.to_string(),
            guild_name: guild_name.to_string(),
            save_mode: if commitment { SaveMode::Commitment } else { SaveMode::ReloadAnytime },
            ..Default::default()
        };
        if !content.storytellers.contains_key(&opts.storyteller) {
            return GString::from(format!("unknown storyteller {}", opts.storyteller).as_str());
        }
        let mut sim = Sim::new(content, &opts);
        sim.world.auto_loot = true;
        self.sim = Some(sim);
        GString::new()
    }

    /// Advance the hall by whole in-game hours (ignored while an expedition is underway).
    #[func]
    fn advance_hours(&mut self, hours: i64) {
        if let Some(sim) = self.sim.as_mut() {
            sim.run_hours(hours.max(0) as u64);
        }
    }

    /// Advance the hall by in-game minutes (ignored while an expedition is underway).
    #[func]
    fn advance_minutes(&mut self, minutes: i64) {
        if let Some(sim) = self.sim.as_mut() {
            sim.run_minutes(minutes.max(0) as u64);
        }
    }

    /// Just the people at home (position, what they're doing) as JSON, for drawing them
    /// every minute (see `gm_sim::snapshot::PeopleSnap`).
    #[func]
    fn people_json(&self) -> GString {
        let Some(sim) = self.sim.as_ref() else { return GString::from("{}") };
        let snap = gm_sim::snapshot::people(&sim.world, &sim.content);
        GString::from(serde_json::to_string(&snap).unwrap_or_else(|_| "{}".into()).as_str())
    }

    /// Step the current expedition by `steps` combat ticks.
    #[func]
    fn step_expedition(&mut self, steps: i64) {
        if let Some(sim) = self.sim.as_mut() {
            for _ in 0..steps.max(0) {
                if sim.world.expedition.is_none() {
                    break;
                }
                sim.step_expedition();
            }
        }
    }

    #[func]
    fn in_expedition(&self) -> bool {
        self.sim.as_ref().is_some_and(|s| s.world.expedition.is_some())
    }

    /// Combat step length in seconds (for pacing playback).
    #[func]
    fn combat_dt(&self) -> f64 {
        self.sim.as_ref().map(|s| s.content.balance.combat.dt as f64).unwrap_or(0.25)
    }

    /// Apply a JSON command (see `gm_sim::sim::Command`). Returns an error message or "".
    #[func]
    fn send_command(&mut self, json: GString) -> GString {
        let Some(sim) = self.sim.as_mut() else { return GString::from("no game") };
        let result = serde_json::from_str::<Command>(&json.to_string())
            .map_err(|e| format!("bad command: {e}"))
            .and_then(|cmd| sim.apply(cmd));
        match result {
            Ok(()) => GString::new(),
            Err(e) => GString::from(e.as_str()),
        }
    }

    /// The whole visible world as JSON (see `gm_sim::snapshot::Snapshot`).
    #[func]
    fn snapshot_json(&self, log_limit: i64) -> GString {
        let Some(sim) = self.sim.as_ref() else { return GString::from("{}") };
        let snap = gm_sim::snapshot::snapshot(&sim.world, &sim.content, log_limit.max(0) as usize);
        GString::from(serde_json::to_string(&snap).unwrap_or_else(|_| "{}".into()).as_str())
    }

    /// Save to an absolute path. Returns an error message or "".
    #[func]
    fn save_game(&self, path: GString) -> GString {
        let Some(sim) = self.sim.as_ref() else { return GString::from("no game") };
        match sim.save_to(Path::new(&path.to_string())) {
            Ok(()) => GString::new(),
            Err(e) => GString::from(e.as_str()),
        }
    }

    /// Load a save made with the same mods. Returns an error message or "".
    #[func]
    fn load_game(&mut self, path: GString, mod_roots: PackedStringArray) -> GString {
        let content = match load_content(&mod_roots) {
            Ok(c) => Arc::new(c),
            Err(e) => return GString::from(e.as_str()),
        };
        match Sim::load_from(content, Path::new(&path.to_string())) {
            Ok(sim) => {
                self.sim = Some(sim);
                GString::new()
            }
            Err(e) => GString::from(e.as_str()),
        }
    }

    #[func]
    fn is_commitment(&self) -> bool {
        self.sim.as_ref().is_some_and(|s| s.world.save_mode == SaveMode::Commitment)
    }

    /// Names of the mods found under these roots, in load order (JSON array).
    #[func]
    fn mods_json(&self, mod_roots: PackedStringArray) -> GString {
        let names: Vec<String> = mod_dirs(&mod_roots)
            .iter()
            .map(|d| ContentDb::dir_layer(d).map(|l| l.name).unwrap_or_else(|e| format!("(broken: {e})")))
            .collect();
        GString::from(serde_json::to_string(&names).unwrap_or_default().as_str())
    }

    /// Storyteller ids and names as JSON: [[id, name, desc], ...].
    #[func]
    fn storytellers_json(&self) -> GString {
        let content = ContentDb::builtin();
        let list: Vec<(String, String, String)> =
            content.storytellers.values().map(|s| (s.id.clone(), s.name.clone(), s.desc.clone())).collect();
        GString::from(serde_json::to_string(&list).unwrap_or_default().as_str())
    }
}

fn mod_dirs(roots: &PackedStringArray) -> Vec<PathBuf> {
    roots.as_slice().iter().flat_map(|r| ContentDb::mod_dirs_in(Path::new(&r.to_string()))).collect()
}

fn load_content(roots: &PackedStringArray) -> Result<ContentDb, String> {
    let dirs = mod_dirs(roots);
    if dirs.is_empty() { Ok(ContentDb::builtin()) } else { ContentDb::with_mods(&dirs) }
}
