---
title: Multi-snippet edit scripts fail on rustfmt-reflowed code (max_width 120); check which edits landed; git mv -k skips untracked files
tags: [tooling, rustfmt, editing, git]
---

# Scripted edits and rustfmt

## Context
Changing many files at once with a python/sed script that replaces exact snippets, or moving files with git.

## Rule
rustfmt reflows code to `max_width = 120` (`rustfmt.toml`), so a snippet copied from memory or from before `cargo fmt` often doesn't match. A script that stops at the first miss leaves the rest undone. `git mv -k` skips files that git doesn't track yet, without saying so.

## Why
Both left half-applied changes that only showed up as later compile errors.

## How to apply
Have edit scripts report every snippet that didn't match instead of stopping silently, and check `git diff --stat` afterwards. Run `cargo fmt --all` before writing replacements against Rust code. Use plain `mv` + `git add` for new files.
