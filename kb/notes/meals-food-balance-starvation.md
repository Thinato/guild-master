---
title: Food is tight - three meals at 0.45 barely outpace decay; any eating penalty must yield to hunger or the 30-day soak test starves people
tags: [balance, needs, meals, tests]
---

# Meals and starvation

## Context
Touching food decay, the schedule in `data/balance.ron`, Eat's restore amount, or anything that makes people eat less (`places.upset_eat_mult`, new seating reactions).

## Rule
Three meals a day (breakfast, lunch, supper at hour 18), each restoring Food 0.45 and Social 0.08. Eating less when upset applies only if the person isn't already hungry (`places.rs`: `if upset && !hungry`).

## Why
With two meals, restore was about 1.1/day against decay of 1.08/day, so the first 0.8x "upset at the table" penalty made `thirty_days_keeps_people_fed_and_sane` fail with "Hal is starving". Supper and the hunger override fixed it.

## How to apply
Any change that cuts food intake: run `cargo test --release -p gm_sim` (the 30-day soak test) and keep the hunger override. Add margin with an extra restore source rather than removing the override.
