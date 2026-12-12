# Guild Master — Game Design Document

Dec 12, 2026 · @Paulo Ricardo Lisecki

## Vision and pillars

Guild Master is an offline, single-player guild management sim in 3D. You lead a guild of adventurers through dungeons, raids and grind zones in an original high-fantasy world inspired by classic MMOs. RimWorld-style systems turn every member into a person with a family, a god and a breaking point.

You are the guild master: you set policy, build the roster and make the hard calls. Your characters carry out those calls through their own skills, moods and personalities.

1. **Stories, not scripts.** Systems collide to produce events nobody wrote: a feud over loot, a grieving brother out for revenge, a healer who loses faith mid-raid.
2. **People over stats.** Traits, needs, relationships and faith matter as much as item level.
3. **Death is permanent, and it matters.** Fallen members stay dead. Their families grieve, their heirlooms are passed down and their memorials stand in the hall.
4. **The world keeps shifting.** Divine blessings change what is strong from season to season, so the obvious build never stays safe for long.
5. **Play your way.** Offline, moddable, with selectable storytellers and difficulty. No live service and no monetization pressure.

## Core loop

&#91;embedded content: core loop · 6 steps\]

The loop never resets cleanly: deaths, grudges and blessings from one expedition change who is available, and willing, for the next. Meanwhile the storyteller and the Divine Tides keep shifting the conditions.

## Characters

Each guild member is a simulated person: class and role decide what they do in combat, while traits, needs and mood decide how well they do it and whether they stay.

- **Class and role:** tank, healer, damage or support, plus a character level from 1 to 100 and a combat spec (see Levels and combat specs below). Classes follow familiar fantasy archetypes (warrior, mage, priest, rogue, hunter, shapeshifter, pact caster).
- **Skills with passions:** profession levels from 1 to 100 (see Professions), plus passions for some professions and combat styles. A passion speeds up learning and gives a mood bonus when the character works in that skill.
- **Traits:** two or three per character, fixed at birth or recruitment. They shape combat, social life and faith.
- **Needs:** rest, food, comfort, social, recognition and faith. Unmet needs add negative thoughts.
- **Mood:** the sum of active thoughts, each with a value and a decay time ("Got my best-in-slot drop +8, 5 days", "Brother died in the Sunken Crypt −30, 60 days").
- **Mental breaks:** below set mood thresholds a character may break. Minor: sulks and skips raid night. Major: loot tantrum or a duel with a guildmate. Extreme: quits the guild, taking their gear, or defects to a rival.

| Trait | Combat effect | Social or faith effect |
| --- | --- | --- |
| Greedy | None | Big mood swings from loot; may ninja-loot under weak loot rules |
| Loyal | None | Much lower chance to quit or defect |
| Hothead | +damage, more mistakes under pressure | Starts arguments; duels after insults |
| Steady hands | Fewer mistakes during boss mechanics | None |
| Zealot | Larger blessings from their god | Clashes with members of rival faiths |
| Faithless | Can never be blessed | Immune to divine wrath |
| Coward | Flees when allies fall | Mocked by brave characters |
| Mentor | None | Recruits learn faster near them |

### Levels and combat specs

Characters level from 1 to 100, as in WoW. Level decides which abilities a character can use and when they unlock their combat spec.

- **XP from kills depends on the level gap.** Equal-level enemies give full XP and higher-level enemies give more. XP tapers off for weaker enemies and drops to zero for anything 10 or more levels below the character, so grinding trivial creatures teaches nothing. Contracts and bosses give bonus XP. All thresholds live in data files for tuning.
- **Abilities unlock by level**, and each class has two or three combat specs (for example a priest's Light or Shadow).
- **The guild master chooses the spec.** At level 10 the player picks each character's spec, and can respec later at a gold cost.
- **Characters have a preferred spec.** It comes from traits, backstory and faith (a follower of Grothak leans toward aggressive specs), and some characters also have a spec they hate.
- **Matching the preference** gives a lasting thought, "Playing my calling +6".
- **Ignoring it** gives "Forced into the wrong spec −8", decaying over about 30 in-game days, plus a **Half-hearted** debuff for the same period: more mistakes and slower reactions in dungeons. Repeated respecs against a character's wishes stack and can trigger a mental break. Adaptable or loyal characters accept the role sooner; stubborn ones never fully do.

### Party chemistry

Characters prefer to hunt and grind with some guildmates and avoid others. Who you put in a party changes both mood and performance.

- **Grouping preferences** come from opinions, traits and shared history: favorite partners and people they'd rather avoid.
- **Party thoughts** when the roster is set: "Grouped with Bren, my favorite partner +5", "Stuck with Kael again −6".
- **Reactions to mistakes depend on the relationship.** When someone stands in the fire or pulls early, a friend covers for them and the party steadies. A disliked partner gets blamed: opinion drops, an argument follows the run, and in extreme cases a character rage-quits mid-run or refuses to group with that person again.
- **Cohesion:** a party that gets along recovers from mistakes faster. A feuding party lets one error snowball into the next.
- **Bonds:** pairs who succeed together grow closer, and a long-standing tank-and-healer duo can earn a small synergy bonus.

## Families, lineage and permadeath

Characters belong to families that span generations, and when one of them dies the death is final. Families raise the cost of every loss, and a lost life raises the stakes of every expedition.

**Relationships.** Every character holds links in a relationship graph: parent, child, sibling, partner, friend, rival, mentor and student. Opinion values between pairs change with shared events (a rescue, a stolen drop, a long raid together).

**Generations.** Characters age on an in-game calendar. Partners in the guild can have children who grow up in the hall's nursery and join as recruits years later, inheriting some traits and their parents' god. Some applicants arrive already related to a member ("the younger sister of your main tank").

**Permadeath.** A character who dies stays dead. Death ripples outward:

- **Grief:** mood penalties scaled by relationship, from "Guildmate died −5" to "My child died −40".
- **Vengeance:** close kin may gain a sworn-enemy bonus against the boss or faction that caused the death, along with a stronger urge to go after it.
- **Heirlooms:** gear can be bequeathed. A father's sword passed to his son keeps its history log.
- **Memory:** a memorial hall records the fallen. Holding a funeral pleases the god of the dead and softens grief.
- **Recovery:** a body left in a dungeon keeps its gear there until a recovery party brings it home.

**Save modes.** As in RimWorld, players pick at the start: a single-save commitment mode where every death sticks, or a reload-anytime mode for players who want a gentler experience.

## Gods and blessings

The gods do the job that balance patches do in an MMO. Each character worships one god, earns its favor by living the way it likes, and may be blessed. Every season the pantheon shifts, making some abilities stronger and others weaker.

### Personal favor

- Every character has a favor meter with their god, filled by the actions that god values and drained by the ones it hates.
- High favor gives a chance of a **personal blessing**: a temporary buff, an extra ability proc, a burst of skill, or in rare cases a miracle that turns a killing blow into a near-death escape.
- Very low favor risks **divine wrath**: a curse, a weakened ability or a crisis of faith that can end in conversion.
- Shrines and a temple in the guild hall let characters pray, which fills their faith need and their god's favor.

### Divine Tides (the "patch")

- At each season change, one or two gods **ascend** and one or two **wane**. Ascendant gods strengthen the abilities in their domain (for example +20% to fire spells); waning gods weaken theirs.
- Tides come with **omens** a few in-game days ahead, so the player can adjust rosters and tactics before the change hits. The omens can be written like patch notes, as a wink at MMO players.
- What decides a Tide: the storyteller, plus total worship across the world, including NPC guilds. Popular gods grow complacent and less popular ones get hungry, which pushes players away from the obvious choice.
- Strategic result: a guild of many faiths is a hedge, while a guild devoted to one god is strong but fragile. Mixing faiths also creates social friction, especially with zealots.

### Starter pantheon (original, placeholder names)

| God | Domain | Pleased by | Angered by | Blessing examples |
| --- | --- | --- | --- | --- |
| Solmara, the Dawn Flame | Light, fire, healing | Healing allies, burning undead, morning prayer | Necromancy, leaving the wounded behind | Stronger heals and fire spells; a second wind |
| Grothak, the Iron Hunger | War, strength | Kills, duels, charging in first | Retreating, pacifism | Rage on low health; armor-piercing strikes |
| Velith, the Quiet Tide | Sea, frost, patience | Rest days, meditation, fishing | Rash actions, waste | Frost slows; cooldowns reset |
| Morrow, Lantern of the Dead | Death, memory | Funerals, memorials, honoring the fallen | Desecrating corpses, forgotten dead | Cheating death once; whispers that warn of boss abilities |
| Kesh, the Coin-Eyed | Trade, luck, greed | Hoarding gold, trading, gambling | Giving loot away | Better drops; lucky crits |
| Ylwen, the Green Mother | Nature, family, growth | Children, gardening, kin harmony | Kin feuds, wasted food | Faster healing; bonuses near family |

**Design rule:** a blessing or a Tide only modifies existing mechanics (numbers, procs, cooldowns) defined in data files. It never adds content the player must use. That keeps Tides cheap to make, easy to mod and safe for balance.

## Gear and loot drama

Gear is kept small, six slots, so attention goes to who gets an item rather than to stat spreadsheets. Loot is where the guild's social life is decided.

**Slots:** main hand, off-hand, head, body, trinket, relic. The relic slot holds heirlooms and holy symbols, which tie gear to families and faith.

**Item properties:**

- Quality tier: Crude, Common, Fine, Masterwork, Legendary.
- Durability, worn down by fights and deaths, repaired in the forge.
- One to three affixes, plus set bonuses on raid gear.
- A history log: kills, previous owners, the boss it dropped from. Heirlooms carry this log down a family line.

**Loot policies.** The guild master picks a policy, and each one changes how members feel about every drop:

| Policy | How it works | Social side effects |
| --- | --- | --- |
| Master looter | You assign every item | Fast and optimal, but every choice is personal; favoritism thoughts pile up |
| Need or greed roll | Members roll on items they can use | Feels fair, wastes items on the wrong people |
| Loot council | Officers vote | Quality depends on officers' traits; council members can be accused of bias |
| Points (DKP) | Attendance earns points, points buy items | Rewards loyalty; long-time members hoard points, new recruits feel locked out |

**Typical loot thoughts:** "Got the drop I wanted +8", "Passed over again −10 (stacks)", "My rival got the drop −6", "The council is rigged −4". A greedy character under weak rules may ninja-loot and vanish with the item, which gives you a story and possibly a manhunt.

## Professions

Anyone can do any profession, but skill and passion make specialists dramatically better, as in RimWorld. A main tank who happens to be the guild's master tailor is exactly the kind of accident the game wants.

### Skill model

- **Levels 1–100 per profession**, independent of character level. A level-12 recruit can be a level-80 jeweler.
- **XP comes from doing the work.** Nodes and recipes near or above the character's profession level give the most XP; anything 20 or more levels below gives none.
- **No caps on attempts.** Anyone can try any node or recipe, but the level gap sets the odds (table below). A low-level miner can swing at a level-100 vein; they will probably fail and may destroy it.
- **Critical failures:** in gathering, the node is destroyed (a dungeon's rare node is gone until the weekly reset); in crafting, the materials are lost and, for risky professions such as alchemy or engineering, the station can be damaged or the crafter injured.
- **Quality comes from margin.** On success, the further the crafter's level is above the recipe's, the better the chance of Masterwork or Legendary. Gatherers well above a node's level get bigger yields and more rare finds.
- **Passion** (none, interested, burning) multiplies profession XP and adds a mood bonus while working. Forcing someone into work they hate adds a negative thought.
- **Mastery perks** unlock at levels 25, 50, 75 and 100 (a miner might become a Gemfinder or a Deep Delver). For now there is no limit on how many professions one character can master.
- **Signed work.** Crafted items record their maker ("Forged by Hilda Stonebrow") in the item's history log. Wearing gear made by a friend or relative gives a small mood bonus, and a famous crafter gains renown.

Starting odds by level gap (target level minus profession level), stored in data files for tuning:

| Level gap | Success | Critical failure |
| --- | --- | --- |
| 0 or less | 100% | 0% |
| 1–10 | 80% | 2% |
| 11–25 | 50% | 8% |
| 26–50 | 20% | 20% |
| 51 or more | 5% | 35% |

### Profession list

| Profession | Kind | Produces | Why it matters on expeditions |
| --- | --- | --- | --- |
| Mining | Gathering | Ore, stone, gems | Harvests dungeon-only veins |
| Herbalism | Gathering | Herbs, reagents | Ingredients for flasks and potions |
| Skinning | Gathering | Hides, scales | Materials from beasts and dragons |
| Fishing | Gathering | Fish, rare catches | Rare cooking ingredients in water dungeons |
| Blacksmithing | Crafting | Weapons, plate armor, repair kits | Field repairs keep durability up mid-raid |
| Tailoring | Crafting | Cloth armor, bags, bandages | Bigger bags mean more loot and supplies carried |
| Leatherworking | Crafting | Leather and mail armor, cloaks | Resistance gear for specific bosses |
| Jewelcrafting | Crafting | Cut gems, rings, trinkets | Socket gems that counter boss damage types |
| Enchanting | Crafting | Affixes; breaks gear into materials | Upgrades existing gear; recycles unwanted drops |
| Alchemy | Crafting | Flasks, potions, transmutes | Raid-wide buffs; emergency healing |
| Cooking | Crafting | Meals and feasts | Food buffs such as mana regeneration for casters |
| Engineering | Crafting | Bombs, traps, gadgets | Utility tools that solve specific mechanics |
| Medicine | Service | Treatment, field care | Fewer deaths among downed characters; faster recovery |

### Dungeon-exclusive resources

Every dungeon has a resource table: common nodes plus rare materials found only there, each with a level. Anyone can try to harvest any node, but a large level gap makes failure likely, and a critical failure destroys the node. That makes roster building tactical: a high-level miner may be worth more than a stronger damage dealer when the rare vein is the prize. Gathering during a run takes time and leaves the gatherer exposed, so it's a risk you choose.

Rare materials link content together. A material from one dungeon often becomes the consumable that makes a later raid boss beatable, which gives players reasons to go back to old content.

| Dungeon (placeholder) | Rare resource | Gathered with | Node level | Becomes | Helps against |
| --- | --- | --- | --- | --- | --- |
| Sunken Crypt | Abyssal Eel | Fishing | 35 | Cooking: Deepwater Feast, strong mana regen | Long fights that drain casters |
| Ember Mines | Emberite ore | Mining | 60 | Blacksmithing: fire-resistant plate | Fire-heavy raid bosses |
| Whispering Grove | Moonpetal | Herbalism | 50 | Alchemy: Flask of Clear Mind | Bosses that silence or confuse |
| Frostfang Caverns | Frostfang hide | Skinning | 50 | Leatherworking: frostward cloaks | Frost bosses |

### Links to other systems

- **Faith:** gods favor certain work. Ylwen likes herbalism and cooking, Grothak likes smithing, Kesh likes trading surplus.
- **Families:** children can inherit a parent's passion, and a master teaches faster when the apprentice is kin or has a mentor nearby.
- **Loot drama:** rare materials need a distribution rule too, and a crafter who keeps making gear for friends first will be noticed.
- **Economy:** surplus sells to trader caravans, and rival guilds may try to poach a famous crafter.
- **Work orders:** at home, RimWorld-style orders keep stock up ("brew flasks until there are 20"); on an expedition, you mark who gathers which resource.

## Guild hall, professions and logistics

The guild hall is the RimWorld colony: a 3D base the player builds, staffs and defends. Raids succeed or fail here, days before anyone leaves.

**Rooms.** Barracks, kitchen, infirmary, forge, alchemy lab, enchanting table, temple and shrines, nursery, training yard, vault and memorial hall. Room quality (size, decor, cleanliness) adds mood thoughts, as RimWorld's room impressiveness does.

**Work priorities.** A RimWorld-style work grid decides who practices which profession while they're at home (see Professions above). Crafting stations in the hall set what can be made, and better stations raise the quality ceiling.

**Supply chain.** Expeditions consume flasks, food buffs, bandages and repair kits. Herbs spoil, ore runs out and a missed brewing day means a raid without flasks. The player sees shortages coming through stockpile alerts.

**Economy.** Gold comes from dungeons, contracts and selling crafts to trader caravans. Members expect a share of income and decent living conditions, and an underpaid guild is an unhappy one.

**Threats at home.** Members who stay behind matter too: rare events such as monster incursions, fires, theft or sabotage by a rival guild test the hall while the main team is away.

## Expeditions: dungeons, raids and combat

Combat is real-time with pause. Characters fight on their own using priority rules you set, and you step in at key moments, much like drafting in RimWorld.

**Expedition types:**

| Type | Group size | Purpose |
| --- | --- | --- |
| Grind zone | 1–5 | XP, materials, low risk |
| Dungeon | 5 | Gear, gold, moderate risk |
| Raid | 10–25 | Best gear and renown, high risk, weekly lockout |
| Contract | Varies | Story and faction quests from the storyteller |

**Flow:**

1. Pick a destination and assemble the roster.
2. Set each character's ability priorities (gambit-style rules such as "heal anyone under 40%") and a plan per boss: positions, cooldown timing, who handles which mechanic.
3. Pack supplies, travel, fight.
4. Watch, pause, and give a few direct orders when needed: pull back, focus a target, use a cooldown now.
5. Bring back loot, injuries and sometimes bodies.

**Execution depends on the person.** Skill, traits and mood change how well a character follows the plan. A stressed healer reacts late; a nervous recruit stands in the fire; a hothead pulls too early.

**Injuries.** Simplified body regions (head, torso, arms, legs) plus afflictions: poison, curse, broken bone, "Shaken". Injured characters recover in the infirmary over days, and some injuries leave lasting scars or traits.

**Wipes.** Each downed character has a chance of dying, set by difficulty. A wipe also costs repairs, morale and supplies. Raid bosses stay dead until the weekly reset, so progress through a raid carries across attempts.

## Storyteller and world events

A storyteller AI paces events based on the guild's wealth, strength and recent losses, so the game alternates between pressure and recovery. The player picks one at the start.

| Storyteller (placeholder) | Style |
| --- | --- |
| The Chronicler | Steady build-up with rising peaks of danger |
| The Hearth-Keeper | Long calm stretches, gentle threats; for players who want to build |
| The Trickster | Random timing and intensity; anything can happen |

**Event categories:**

- **World:** a world boss wakes, a plague spreads, a festival opens, an invasion threatens a city.
- **Divine:** omens, Divine Tides, miracles, heresy, a prophet who wants to convert your members.
- **Social:** an applicant arrives, a proposal, a birth, a feud, a rival guild's offer to poach your star.
- **Economic:** a trader caravan, a shortage, a price crash.
- **Home:** fire, theft, monster incursion.

**Rival guilds.** Simulated NPC guilds race you for realm-first kills, recruit from the same pool and react to your reputation. A realm progress board shows the race.

## Scale and delegation

A guild of 20 to 60 members can't be micromanaged, so the player's tools move from clicking on units to running an organization.

- **Policies:** loot rules, raid attendance, recruitment standards, rest days, faith tolerance (open, favored god, single faith).
- **Officers:** promote characters to Raid Leader, Quartermaster, Recruiter, Chaplain or Class Lead. Their skills and traits decide how well your orders are carried out, and officers create their own drama.
- **Schedules and standing orders:** raid nights, training days, work priorities, roster templates per raid.
- **Notifications:** important events arrive as letters, as in RimWorld; everything else goes to a searchable guild log.

## Setting, tone and IP boundaries

The world is original high fantasy that captures the feel of classic MMOs without borrowing any specific property.

- **Borrow the feel:** rival factions, capital cities, dungeons tiered by level, raid tiers, generic class archetypes (warrior, mage, priest, rogue, hunter), guild culture and MMO in-jokes.
- **Never borrow:** names, places, characters, lore, factions, logos, signature class names or a look-alike art style from any existing game.
- **Tone:** grounded with dry humor, like RimWorld's stories of failure, mixed with MMO nostalgia. Divine omens written like patch notes are one example of the wink.
- **Art direction:** stylized low-poly 3D with a top-down to three-quarter camera. It reads clearly at a distance and is cheap to produce.
- **Name:** "Guild Master" is the working title. Check trademarks and Steam store listings for conflicts before any public release.

## Technology decision

**Decision: Rust, with a simulation core that doesn't depend on any engine, rendered in Godot 4 through godot-rust (gdext). Bevy is the runner-up.**

### Why Rust over C++

- The game is a simulation first: thousands of interacting entities, parallel systems and a long-lived save state. Rust's compiler rules out memory errors and data races that would otherwise show up as rare, hard-to-reproduce bugs.
- It suits Claude Code better. Cargo, strong types and strict compiler errors give the agent fast feedback, and code with undefined behavior rarely compiles.
- C++ only has a clear advantage alongside Unreal, and Unreal is too heavy for a UI-heavy management sim. Visual fidelity isn't this game's bottleneck.

### Engine options

| Option | Strengths | Risks | Verdict |
| --- | --- | --- | --- |
| Godot 4 + gdext (Rust) | Mature 3D renderer, animation and navigation; strong UI system for a menu-heavy sim; editor for scenes; exports to Linux, macOS and Windows | [gdext](https://github.com/godot-rust/gdext) is still pre-1.0; calls across the language boundary cost time, so the sim must cross it once per tick, not per entity | **Chosen** |
| Bevy (all Rust) | One language end to end; ECS fits simulation; code-only workflow suits agents | A breaking release roughly every three months ([Bevy README](https://docs.rs/crate/bevy/0.18.0/source/README.md)), now at [0.20](https://bevy.org/news/bevy-0-20/); no official editor yet; UI still maturing; AI models often know older APIs, so Claude Code may write outdated Bevy code | Runner-up |
| Unreal 5 (C++) | Best visuals and tooling, large-scale entity framework | Heavy toolchain, slow iteration, Blueprints and binary assets fit poorly with an agent-driven workflow | No |
| Custom engine | Total control | Years of work before any gameplay | No |

### The rule that keeps this reversible

The simulation core (`gm_sim`) is a plain Rust crate with no engine dependency. It runs headless, takes commands and produces snapshots and events. The engine only displays state and sends input. If Godot stops fitting, swapping to Bevy means rewriting the presentation layer, not the game.

### Supporting stack

- **State:** plain structs in generational arenas (`slotmap`) to start; adopt an ECS only if profiling or system count calls for it.
- **Determinism:** fixed simulation tick plus a seeded RNG (`rand_chacha`), so any bug can be replayed from a seed and a command log.
- **Content as data:** classes, traits, gods, items, bosses and Divine Tides defined in RON files through `serde`, which makes the game moddable from day one.
- **Saves:** versioned, `serde`-serialized and compressed.
- **Modding later:** scripting via Lua (`mlua`) or Rhai once the data format is stable.
- **Testing:** unit tests per system, property tests for mood and economy math, and headless soak tests that simulate ten in-game years.
- **Platforms:** Linux first, then macOS, with Windows builds from CI.

## Architecture

&#91;embedded content: crate architecture · sim core, bridge, presentation\]

`gm_sim` owns every rule and all game state. Godot only renders snapshots and sends commands through one bridge crate, so the same core runs in headless tests and could move to Bevy later.

## Milestones for the Claude Code handoff

Build the simulation headless first and add 3D only once the stories are already happening in a text log. Each milestone ends with passing tests and a demo command.

1. **M0 — Workspace.** Cargo workspace with `gm_sim`, `gm_cli`, `gm_godot`; CI, formatting, linting, a `CLAUDE.md` with conventions and the "no engine in gm\_sim" rule.
2. **M1 — People.** Characters, traits, levels and XP, combat specs with preferences, needs, thoughts, mood, calendar and fixed tick. Demo: `gm_cli` simulates 30 days and prints mood logs.
3. **M2 — Relationships.** Relationship graph, opinions, party chemistry, families, aging, births, grief. Demo: a 10-year soak run produces families and deaths.
4. **M3 — Faith.** Pantheon from data files, favor, personal blessings, wrath, Divine Tides with omens.
5. **M4 — Combat.** Headless real-time combat: party against a scripted boss, priority rules, injuries, wipes, deaths. Demo: a text combat log.
6. **M5 — Gear and loot.** Six slots, quality, durability, history logs, heirlooms, the four loot policies and their thoughts.
7. **M6 — Professions.** Profession levels and passions, mastery perks, level-gap success and critical failure (including destroyed nodes), recipes from data files, quality by skill, dungeon resource tables and gathering during runs, work orders. Demo: a dungeon run with a miner, then crafting gear from the haul.
8. **M7 — Storyteller.** Three storytellers, event system, rival guilds, mental breaks wired to events.
9. **M8 — Godot bridge.** gdext extension, command and snapshot protocol, a 3D guild hall view with characters walking around, basic UI panels.
10. **M9 — Expeditions in 3D.** Dungeon view, pause and orders, roster and plan screens, gathering nodes.
11. **M10 — Hall building.** Room placement, crafting stations, work grid UI, stockpiles, supply chain.
12. **M11 — Saves and modding.** Versioned saves, commitment mode, mod loading from RON folders.

**Vertical slice target (end of M9):** a 12-member guild, one dungeon with a rare resource, one raid boss, three gods, two professions, one storyteller, and a death that leaves a sibling grieving.

**Working with Claude Code:** one milestone per epic, broken into small issues with acceptance criteria. Ask for tests and a `gm_cli` demo command in every issue, and keep balance numbers in data files so tuning never needs code changes.

## Open questions

- [ ] Is the guild master a character who can die? If so, succession becomes a mechanic: an heir or an officer takes over.
- [ ] Is resurrection ever possible, for example as an extremely rare miracle, or is death always final?
- [ ] Time scale: how many in-game days per raid week, and how fast do characters age so that generations happen within one playthrough?
- [ ] Final class list and how many talents per class.
- [ ] How much direct control in combat: pause-and-order only, or full unit control as an option?
- [ ] Scripting language for mods: Lua or Rhai.
- [ ] Art style specifics and the camera's default angle.
- [ ] Is the name "Guild Master" available for a commercial release?
- [ ] Caps: should anything be limited, such as how many professions one character can master?
- [ ] Can a character's preferred spec change over time, for example after a life event or a god's blessing?
- [ ] How expensive should a respec be, in gold and in mood?

## Sources

- [Bevy 0.20 release notes](https://bevy.org/news/bevy-0-20/)
- [Bevy README: release cadence and status](https://docs.rs/crate/bevy/0.18.0/source/README.md)
- [godot-rust (gdext) repository](https://github.com/godot-rust/gdext)
- [godot-rust book](https://godot-rust.github.io/book/)
