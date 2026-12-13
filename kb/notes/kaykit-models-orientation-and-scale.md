---
title: KayKit models face +Z (rotate by PI), use 0.7 m per unit; characters 0.8, children 0.5; commit .import files
tags: [godot, models, assets, kaykit]
---

# KayKit models: orientation and scale

## Context
Adding or placing 3D models through `godot/scripts/models.gd` (`figure`, `character`, `prop`), from `godot/assets/kaykit/` (CC0 packs) or `godot/assets/models/` (made in Blender).

## Rule
KayKit models face +Z, so `models.gd` sets `rotation.y = PI`. `KAYKIT_SCALE` = 0.7 m per KayKit unit; `character()` adds 0.8 for adults and 0.5 for children; `prop()` scales a model to the sim's furniture footprint. Enemy looks (model, scale, tint) are data in `data/enemies.ron`. Commit Godot's `.import` files next to assets (`godot/.godot/` stays ignored). Some KayKit files are plain `.glb` (chest, chest_gold, wall_doorway), not `.gltf.glb`.

## Why
Without the turn, people walk backwards and face away from tables. Godot recommends committing `.import` files so every checkout (and CI) imports assets with the same settings.

## How to apply
Put new models through `models.gd` instead of loading them directly, and keep the primitive fallback for when a file is missing. Credit new packs in PLAYING.md and keep their LICENSE file in the asset folder.
