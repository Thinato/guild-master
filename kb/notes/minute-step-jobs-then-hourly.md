---
title: The hall steps by the minute (agents.rs); world.tick still counts hours; needs refill only while doing the job
tags: [sim, tick, agents, needs, jobs]
---

# Minute steps, hourly bookkeeping

## Context
Changing `Sim::step_minute` / `hour_turns` in `crates/gm_sim/src/sim.rs`, the job logic in `crates/gm_sim/src/agents.rs`, or anything that restores needs or credits work.

## Rule
`step_minute` advances `world.minute`; at 60 it runs `hour_turns` (tick += 1, room thoughts via `agents::hourly`, `mood::refresh`, mental breaks, daily systems at midnight), then `agents::step` moves everyone: drain needs by decay/60, replace a finished job (`done` -> `choose`), walk, `arrive`, then `work_minute` (restore at `activity_restores`/60 x room x `job.restore_mult`; work credited every 60 worked minutes through `professions::work_hour`). `Sim::tick` = 60 minutes. Code that needs "what is X doing" reads `world.agents[id].job` (`task`, `arrived`, `activity`); `ch.activity` mirrors the job's activity.

## Why
The user wanted RimWorld-style life: people visibly walk to things and nothing moves while paused. Keeping `tick` in hours left calendars, thoughts, cooldowns and expeditions untouched. Restoring only after arriving is what makes walking matter (and what made one-hour free slots too short until free hours became one need-driven block).

## How to apply
New "doing X restores Y" effects: data in `activity_restores` or `Job.restore_mult`, not a new multiplier elsewhere. Effects that used to happen "per hour of an activity" become per-minute (divide by `MINUTES_PER_HOUR`) or credited every 60 minutes like work. Check a change with `cargo run --release -p gm_cli -- day [--days N]`, which prints when each person starts doing something new.
