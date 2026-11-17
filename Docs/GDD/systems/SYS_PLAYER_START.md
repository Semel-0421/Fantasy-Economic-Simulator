---
doc: SYS-PLAYER-START
title: Player start
status: draft
updated: 2026-10-27
related: [SYS-BANKING, SYS-INVENTORY, DEC-040]
---

# Player start

## Purpose
The opening shapes the first goal: a peddler with no bank access builds a base before credit is possible.

## Rules
- [Draft] A world build fails with a continent-specific error when opening coin reservations (including facility cash and noble purses) plus starting stock value exceed that continent's coin supply; the guard never adjusts `currency.coin_supply` (economy-flow 13.3). Stock remains goods, not a coin transfer in the opening ledger.
- [Draft] Full scale opens with 50,000,000 coins per continent (Task 10, user-approved supply exception): measured opening reservations for seeds 1-3 require at most 47,137,964 including stock and the supply-dependent bank reserves. Free-mode supply is unchanged.
- [Confirmed] The player always starts in a randomly chosen village (DEC-040).
- [Confirmed] Villages have no bank, so the player cannot borrow until reaching a city with assets that can
  serve as collateral (DEC-040, DEC-032, DEC-038).
- [Draft] Starting cash stays the config value `player.start_cash`; the starting cart is empty.
- [Draft] `world.prehistory_weeks` (0–104; free mode 26, full scale 20 since the living start is on, DEC-139) runs the normal economy before player placement; scenario warm-up follows it. The calendar continues, and saved `world.start_mark` records placement so opening protection, objectives and player statistics start at arrival.

## Unity implementation notes
- The village is picked with `DetRandom` from the world seed, so the same seed always starts in the same
  village and saves stay deterministic.
- `player.start_node` is a test/debug override; the shipped `config.csv` leaves it out ([Draft], Claude's
  proposal). Implemented in P2: `AgentsModule` picks the village with the `agents.player.start` stream.
- Starting cash is paid in the start continent's coin.
