---
title: Rooms need doorways (top-row rooms are sealed by the room below); pathfinding is the hot spot, so it is cached and weighted
tags: [sim, nav, pathfinding, performance, rooms]
---

# Walking grid: doorways and cost

## Context
Changing `crates/gm_sim/src/nav.rs`, room walls (`hall.gd` `_door_wall`), the hall layout in `data/rooms.ron`, or adding agents/jobs that re-path often.

## Rule
Walls are N/W/E with a doorway of `rooms.ron` `door` width in the middle of each; the south side is open. Nav and the 3D walls must agree. Path search is weighted A* (heuristic x1.5) with string-pulling, cached by (start square, goal square) in `Nav.cache`; the grid is rebuilt when `layout_key` (room ids, kinds, positions, tiers) changes. Unreachable goals fall back to a straight line.

## Why
The starting layout stacks rooms vertically, so each top-row room's open south side faces the north wall of the room below: without doorways they were sealed and people walked through walls. Pathfinding was about 75% of the run time (a 365-day soak took 15 s in release); the cache and the weighting brought it to about 5 s.

## How to apply
After layout changes, `nav::tests::paths_go_around_walls_not_through_them` checks that every room is reachable from the gate. Avoid choosing a new random destination every minute (each one is a cache miss); jobs should last minutes, not one step. Profile with `sample <pid> 3` on a running `gm_cli soak --days 2000`.
