# Tile map, stage 5: report

Branch `claude/relaxed-rubin-2zlkts`, on top of `origin/claude/m3-map` and `origin/claude/m3-waste`
(`19afe91d`, merged at the end; `Travel` has a `way` since). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-5.md`. Parts 1 and 2 are
built, part 3 (quote of three ways and ranking) is planned only; `commands/travel.rs` is as stage 3 left it.

## Public names

- **Views** (`fes_sim::views`): `MapTilesView.land: Option<MapLandView {holder, road, flow, shore}>`,
  left out of the JSON for a set without the columns; `player_place(ctx) -> Option<PlayerPlaceView
  {node, tile, region, on_the_road, destination, arrival_turn}>`; `tiles_in_reach(ctx, walked,
  guards) -> Result<Vec<TileInReach {way, time_permille, left_permille, carriage, base_fee, guards,
  currency, tolls, danger, affordable}>, RejectReason>`. `walked` are the steps already queued for
  this week.
- **Commands** (`PlayerCommand`): `WalkTiles {tiles, guards}`, `LeaveGoods {good, quantity}`.
- **Events** (`SimEventRecord`): `PlayerWalked {from, to, carriage, base_fee, guards, currency,
  turn}`, `TollPaid {node, coins, currency, turn}`, `GoodsLeft {tile, good, quantity, turn}`. The
  week's encounter is the known `TripEncounter`, with the destination -1 on the open way.
- **State**: `PlayerState.walk: Option<Walk {tile, region, fee_paid}>`, saved after the coins and
  only for a map with territory (count of tiles, tile, region, fee_paid); a save with another count
  of tiles is refused. Other maps keep their save bytes. `PlayerState.week` (time, danger, guards of
  the week) is not saved: orders and the close of the week run in one pass.
- `is_travelling()` is true on a tile without a settlement as well.

## Rules as built

- An order is carried out whole or not at all; the reason names the first step that fails
  (`WeekSpent` with `left_permille` and `needed_permille`, `NoLicence`, `NoFunds`, `CartFull`).
- Carriage: units times the week's charge a unit, which is rounded up once a week over all orders.
  The base fee is due at the first road step after a settlement; passing one makes it due again.
- Tolls and licence come from stage 3's `LastRegion`; goods are valued at the core town of the
  region entered, goods without a market there at 0. The licence is asked of a loaded cart only.
- Danger: sum over the steps, each times what the army of the holding nation leaves, then times
  cargo value and guards; one roll when the week closes, before an arrival.
- An order that ends in a settlement ends the week; the player arrives the turn after, as after a
  route of one week. Passing through opens no market.

## Choices under section 11

1. Guards are hired for a week, at the price of a trip's guards, paid once a week.
2. No insurance for free movement.
3. The specialty surcharge is due when an order ends in the settlement by road, not in passing.
4. Carriage, base fee and guards go to the households of the settlement last left or passed when the
   order is given, in its coin; tolls in the coin of the region entered.
5. Goods are left behind only on a tile without a settlement, booked as goods lost on the road.
6. The base fee is due with an empty cart too, as for a trip today.

## For the lead: the design against itself

- 7.4 lets the player stand in the settlement "when the next week opens", and also asks for an
  arrival as after a route of one week today. Today's route opens the market one turn later; the
  second reading is built (`commands/walk.rs`, `apply`).
- "Six tiles a week" on a road does not hold with 167 permille a tile: six are 1002. Five fit. 166
  in `road.tile_time_permille` would give six.

## Waits

- `TileCosts` holds the roads that the route table counts; a road built this week is shown in the
  map view at once but costs as open ground until the table takes it over.
- Works and rights in the map view: stage 4. Part 3: word from the lead.

## Follow-up of the second review

`consolidate` asks every eligible fund for its coins again; the list of selling funds serves the
refusal only. No test: the case needs two funds short in one company, a bond of the first that the
resale gives to the second, and the second's coins between its remainder and that remainder plus
the price; the resale picks its buyers itself, so the set-up is longer than a few lines.

## Checks

- fmt and clippy (`--workspace --all-targets --all-features -D warnings`) clean.
- 290 tests passed after the last merge: the 21 new ones (`walk`, `walk_state`, `tile_view`) and the neighbours (tiles,
  trails, travel, waiting, player state, encounters, statement, preview, saves, write guard, tolls,
  gates, licences, share capital, shorts).
- Six rules broken on purpose. Five were caught at once; rounding the carriage by the step was not,
  so the test now walks a paved tile four times, where the two sums differ (asserted).
- In every test that moves money the coins are counted before and after; goods leave the cart by
  `LeaveGoods` and an encounter only. Two runs are equal, and so is a run reloaded each week.

Not checked: no full suite and no long run with stage 5; no run on the `next/` sets with a player who
walks; the web front end does not know the new commands and events yet.
