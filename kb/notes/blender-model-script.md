---
title: Custom models come from tools/blender/make_models.py, run headless; reset() must clear the material cache; preview in Godot
tags: [blender, models, assets, tools]
---

# Making custom models in Blender

## Context
Adding or changing a custom low-poly model (Wyrm, Anvil, Stove, Cauldron, TrainingDummy, Hearth, Pine, Deer, Rock) exported to `godot/assets/models/`.

## Rule
Run `/Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup --python tools/blender/make_models.py` (Blender 5.3). The helpers (`box`, `cyl`, `sphere`, `g()`, `grot()`) take game axes; the glTF exporter turns Blender's Z-up into Y-up. `reset()` must clear `_mats`. To look at the result, run a throwaway `extends SceneTree` script with `godot --path godot -s script.gd` (not headless), save `get_root().get_texture().get_image()`, and use `look_at_from_position` (plain `look_at` fails before the node is in the tree).

## Why
`read_factory_settings` deletes materials but the Python cache kept them, giving "StructRNA of type Material has been removed". Rotations are easy to get backwards (the wyrm's neck first pointed down), so every model needs a look.

## How to apply
Add a model as a new function in the script, export, preview, then hook it up through `models.gd`. The Blender MCP server is also set up for Claude Code (local scope); it needs Blender open with the add-on's "Start MCP Server" clicked, and a new Claude session to see its tools.
