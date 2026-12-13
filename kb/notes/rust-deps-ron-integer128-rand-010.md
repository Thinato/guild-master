---
title: ron needs the integer128 feature (ChaCha state in saves); rand 0.10 sampling lives on rand::RngExt
tags: [rust, dependencies, save, rng]
---

# Dependency quirks: ron and rand

## Context
Touching `Cargo.toml` dependencies, save files (`crates/gm_sim/src/save.rs`), or code that draws random numbers.

## Rule
`ron` is built with `features = ["integer128"]`: the saved ChaCha8 RNG state holds a u128. In rand 0.10, `random_range`, `random_bool` and the other sampling methods are on the `rand::RngExt` trait; import it.

## Why
Without `integer128`, saving fails at runtime on the RNG field. Older rand examples (`gen_range`, `Rng`) don't compile with 0.10.

## How to apply
Keep the ron feature when upgrading. When code using `world.rng` won't compile, add `use rand::RngExt;` before changing the call.
