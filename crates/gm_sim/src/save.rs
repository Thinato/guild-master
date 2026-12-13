//! Saves: versioned, serde-serialized (RON) and deflate-compressed.
//!
//! File layout: `GMSAVE` magic, a little-endian u32 format version, then the compressed RON
//! of a [`SaveFile`]. The header can be read without decompressing, so newer saves are
//! refused with a clear message. Loading checks the world against the content it is loaded
//! with, so a missing mod is an error instead of a crash later.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::content::ContentDb;
use crate::sim::Sim;
use crate::world::World;

pub const MAGIC: &[u8; 6] = b"GMSAVE";
/// Bump when the save format changes; add a migration in `from_bytes` for older versions.
pub const SAVE_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SaveMode {
    /// One save that the game keeps overwriting: every death sticks.
    Commitment,
    /// Save and load whenever you like.
    #[default]
    ReloadAnytime,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveFile {
    pub version: u32,
    pub game_version: String,
    pub mods: Vec<String>,
    pub date: String,
    pub world: World,
}

/// What the header says, without loading the world.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveHeader {
    pub version: u32,
}

pub fn to_bytes(world: &World, content: &ContentDb) -> Result<Vec<u8>, String> {
    let file = SaveFile {
        version: SAVE_VERSION,
        game_version: env!("CARGO_PKG_VERSION").to_string(),
        mods: content.mods.clone(),
        date: crate::calendar::format(&content.balance.calendar, world.tick),
        world: world.clone(),
    };
    let text = ron::to_string(&file).map_err(|e| format!("could not serialize the save: {e}"))?;
    let mut out = Vec::with_capacity(text.len() / 4);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    let mut enc = flate2::write::DeflateEncoder::new(out, flate2::Compression::default());
    enc.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    enc.finish().map_err(|e| e.to_string())
}

pub fn read_header(bytes: &[u8]) -> Result<SaveHeader, String> {
    if bytes.len() < 10 || &bytes[..6] != MAGIC {
        return Err("not a Guild Master save".into());
    }
    let version = u32::from_le_bytes(bytes[6..10].try_into().expect("4 bytes"));
    Ok(SaveHeader { version })
}

pub fn from_bytes(bytes: &[u8], content: &ContentDb) -> Result<SaveFile, String> {
    let header = read_header(bytes)?;
    if header.version > SAVE_VERSION {
        return Err(format!("this save is from a newer version of the game (format {})", header.version));
    }
    if header.version == 0 {
        return Err("unsupported save format 0".into());
    }
    let mut text = String::new();
    flate2::read::DeflateDecoder::new(&bytes[10..])
        .read_to_string(&mut text)
        .map_err(|e| format!("corrupt save: {e}"))?;
    let mut file: SaveFile = ron::from_str(&text).map_err(|e| format!("corrupt save: {e}"))?;
    if file.mods != content.mods {
        return Err(format!(
            "this save was made with mods [{}] but the game is running [{}]",
            file.mods.join(", "),
            content.mods.join(", ")
        ));
    }
    validate_world(&file.world, content)?;
    if let Some(e) = file.world.expedition.as_mut()
        && let Some(b) = e.battle.as_mut()
    {
        b.attach(content);
    }
    Ok(file)
}

/// Every content id the world refers to must exist in the content it's loaded with.
pub fn validate_world(world: &World, content: &ContentDb) -> Result<(), String> {
    let mut missing = Vec::new();
    let mut need = |kind: &str, ok: bool, id: &str| {
        if !ok {
            missing.push(format!("{kind} '{id}'"));
        }
    };
    for c in world.chars.values() {
        need("class", content.classes.contains_key(&c.class), &c.class);
        for t in &c.traits {
            need("trait", content.traits.contains_key(t), t);
        }
        for t in &c.thoughts {
            need("thought", content.thoughts.contains_key(&t.id), &t.id);
        }
        for e in &c.effects {
            need("effect", content.effects.contains_key(&e.id), &e.id);
        }
        for i in &c.injuries {
            need("injury", content.injuries.contains_key(&i.id), &i.id);
        }
        for p in c.professions.keys() {
            need("profession", content.professions.contains_key(p), p);
        }
        if let Some(g) = &c.god {
            need("god", content.gods.contains_key(g), g);
        }
    }
    for i in world.items.values() {
        need("item", content.items.contains_key(&i.def), &i.def);
        for a in &i.affixes {
            need("affix", content.affixes.contains_key(a), a);
        }
    }
    for m in world.stockpile.keys() {
        need("material", content.materials.contains_key(m), m);
    }
    for r in &world.rooms {
        need("room", content.rooms.contains_key(&r.kind) && content.rooms[&r.kind].tiers.len() > r.tier, &r.kind);
    }
    for o in &world.work_orders {
        need("recipe", content.recipes.contains_key(&o.recipe), &o.recipe);
    }
    need("storyteller", content.storytellers.contains_key(&world.story.storyteller), &world.story.storyteller);
    if let Some(e) = &world.expedition {
        need("dungeon", content.dungeons.contains_key(&e.spec.dungeon), &e.spec.dungeon);
    }
    missing.sort();
    missing.dedup();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("this save needs content the game doesn't have: {}", missing.join(", ")))
    }
}

impl Sim {
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let bytes = to_bytes(&self.world, &self.content)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // Write then rename, so a crash mid-save never destroys the previous save.
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn load_from(content: Arc<ContentDb>, path: &Path) -> Result<Sim, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file = from_bytes(&bytes, &content)?;
        Ok(Sim { content, world: file.world })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::NewGame;

    fn digest(sim: &Sim) -> String {
        let chars: Vec<String> = sim
            .world
            .chars
            .values()
            .map(|c| format!("{}:{}:{:.4}:{:.3}:{:?}", c.name, c.level, c.xp, c.mood, c.status))
            .collect();
        format!("{}|{}|{}|{}", sim.world.tick, sim.world.gold, sim.world.log.len(), chars.join(","))
    }

    #[test]
    fn save_load_continues_identically() {
        let content = Arc::new(ContentDb::builtin());
        let mut a = Sim::new(content.clone(), &NewGame { seed: 5, ..Default::default() });
        a.world.auto_loot = true;
        a.run_days(20);
        // Mid-expedition, so the battle state round-trips too.
        let party: Vec<crate::CharId> = a.world.active_ids().into_iter().take(5).collect();
        let spec = crate::expedition::ExpeditionSpec {
            dungeon: "ember_mines".into(),
            party,
            plan: Default::default(),
            gatherers: Default::default(),
            leader: None,
        };
        a.world.expedition = Some(crate::expedition::Expedition::start(&mut a.world, &content, spec).unwrap());
        for _ in 0..30 {
            a.step_expedition();
        }
        let bytes = to_bytes(&a.world, &content).unwrap();
        assert_eq!(read_header(&bytes).unwrap().version, SAVE_VERSION);
        let mut b = Sim { content: content.clone(), world: from_bytes(&bytes, &content).unwrap().world };
        for sim in [&mut a, &mut b] {
            while sim.world.expedition.is_some() {
                sim.step_expedition();
            }
            sim.run_days(30);
        }
        assert_eq!(digest(&a), digest(&b));
    }

    #[test]
    fn newer_and_foreign_saves_are_refused() {
        let content = ContentDb::builtin();
        let world = Sim::new(Arc::new(content.clone()), &NewGame::default()).world;
        let mut bytes = to_bytes(&world, &content).unwrap();
        bytes[6..10].copy_from_slice(&(SAVE_VERSION + 1).to_le_bytes());
        assert!(from_bytes(&bytes, &content).unwrap_err().contains("newer"));
        assert!(from_bytes(b"hello world", &content).unwrap_err().contains("not a Guild Master save"));
    }

    #[test]
    fn saves_remember_their_mods() {
        let base = ContentDb::builtin();
        let mut files = std::collections::BTreeMap::new();
        files
            .insert("traits.ron".to_string(), r#"[(id: "iron_stomach", name: "Iron stomach", desc: "x")]"#.to_string());
        let modded =
            ContentDb::from_layers(&[ContentDb::builtin_layer(), crate::content::Layer { name: "m".into(), files }])
                .unwrap();
        let mut world = Sim::new(Arc::new(modded.clone()), &NewGame::default()).world;
        let id = world.active_ids()[0];
        world.chars[id].traits.push("iron_stomach".into());
        let bytes = to_bytes(&world, &modded).unwrap();
        assert!(from_bytes(&bytes, &base).unwrap_err().contains("mods"));
        assert!(from_bytes(&bytes, &modded).is_ok());
    }

    #[test]
    fn saves_are_compact_and_files_round_trip() {
        let content = Arc::new(ContentDb::builtin());
        let mut sim = Sim::new(content.clone(), &NewGame { seed: 9, ..Default::default() });
        sim.run_days(60);
        let dir = std::env::temp_dir().join(format!("gm_save_test_{}", std::process::id()));
        let path = dir.join("slot.sav");
        sim.save_to(&path).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        assert!(size < 400_000, "save is {size} bytes");
        let back = Sim::load_from(content, &path).unwrap();
        assert_eq!(digest(&back), digest(&sim));
        let _ = std::fs::remove_dir_all(dir);
    }
}
