# Tile map, stage 5: report

Branch `claude/relaxed-rubin-2zlkts`, on top of `origin/claude/m3-map` and `origin/claude/m3-waste`
(`19afe91d`, merged at the end; `Travel` has a `way` since). Plan: `Docs/superpowers/plans/2026-12-25-tile-map-stage-5.md`. Parts 1 and 2 are
built, part 3 (quote of three ways and ranking) is planned only; `commands/travel.rs` is as stage 3 left it.

## Public names

- **Views** (`fes_sim::views`): `MapTilesView.land: Option<MapLandView {holder, road, paving, flow, shore,
  works}>`,
  left out of the JSON for a set without the columns; `player_place(ctx) -> Option<PlayerPlaceView
  {node, tile, region, on_the_road, destination, arrival_turn}>`; `tiles_in_reach(ctx, walked:
  &WalkTiles, guards) -> Result<Vec<TileInReach {way, time_permille, left_permille, carriage, base_fee, guards,
  currency, tolls, danger, affordable}>, RejectReason>`. `walked` joins the orders already
  queued for this week: all their tiles, and `guards` if one of them hired some; `guards` alone is
  the choice of the next order.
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

## Works in the map view

On the joined tree (stages 1 to 5), from stage 4's `TileWorks` and `TileRoads`:

- `MapLandView.paving: Vec<u8>`, one entry a tile: the quarters of paving that stand, 0 to 4. The
  grade stays in `road`.
- `MapLandView.works: Vec<MapWorkView {kind, tiles, granted_by, holder, duty, term, lost_when,
  finished, finished_by}>`, one entry a work and not a tile, because a tile can be in several
  (a mine beside a road). `kind` is the number of `WorkKind` (0 farmland, 1 mine, 2 harbour, 3 road, 4 paving, 5 highway); `finished`
  false is under way; `finished_by` is the week it is due or was, -1 for a work of the map file.
- `MapWorkHolder {Nation(node), Player, Nobody}`; the nation is its node, as in `holder`.
- The rights (7.7): `granted_by: Vec<i32>`, the nodes that granted it (regions, the nation on crown
  waste); `duty: world::WorkDuty {None, Upkeep}`; `term: Option<i32>`, the week the right ends by
  itself, None for every work of today; `lost_when: world::WorkLoss {Never, PavingGone}`.
- Left out: the ends of a road and the condition (`paving` shows it by quarters).

## Follow-up of the second review

`consolidate` asks every eligible fund for its coins again; the list of selling funds serves the
refusal only. No test: the case needs two funds short in one company, a bond of the first that the
resale gives to the second, and the second's coins between its remainder and that remainder plus
the price; the resale picks its buyers itself, so the set-up is longer than a few lines.

## Review follow-ups

Tests for 1, 2, 3 and 6 were red before the repair.

1. `9c7b6665` **Preview.** `preview_queued` keeps `loss_evidence` and puts it back; the test compares
   the evidence (`inventory_write_offs`). Read through the plain fields of `WorldState`: a player
   command reaches `loss_evidence` by `LeaveGoods`, by `Travel` (encounter) and by delivering a
   town's request (`consign_bought`); one repair covers all three. **Not restored**, and by reading
   the code not written by any player command: `journal_archive`, `exchange_budget`,
   `inventory_notes`, `contract_cash`, `newspapers`, `metal_years`, `stats_history`,
   `freight_evidence`, `merchant_freight`, `venture_freight`, `price_evidence`,
   `regional_evidence`, `production_evidence`, and `stats_series` except its public wages. Of the
   services the commands write `BondOffers` and `CreditStats`; both were restored already.
2. `04d7425b` **Scenarios.** `WalkTiles` and `tiles_in_reach` answer `ScenarioUnsupported`.
   `LeaveGoods` needs a player on a tile without a settlement, which a scenario never has: it stays
   `NotTravelling`.
3. `5425d72e` **Guards in the view.** See `tiles_in_reach` above; the row's guards are what the next
   order pays, for all three mixes of earlier and next orders.
4. `5425d72e` **Note for the client:** the view reads the cart of the running week. Goods that a
   queued order buys, sells or leaves behind are not counted in carriage, tolls, licence or danger.
   Said in the doc comment; reading after the queue would need the preview's save and restore.
5. `27b5b646` **Tests:** `CartFull`; five orders queued in one `step()` (four fit, one rounding, one
   roll); both outcomes of an encounter.
6. `e481e333` **Titled goods in the cart: reachable, repaired.** No lot under a carriage contract
   gets there. But goods returned to a facility's warehouse carry the title of the facility, and
   `MoveCargo` took that title along into the cart, for instance after the player bought the
   facility. Then the encounter counted the lot and `take_with_basis` would assert, in `Travel` as
   well. `move_player_lots` now drops the title. The test is on the cargo table; the whole chain
   (return, purchase, move, encounter) was not played.

## Part 3: the planned journey

**Public names**

- `views::journey_quote(ctx, destination, order: [Criterion; 3], guards, insurance) ->
  Result<JourneyQuote {ways: [PlannedWay; 3], recommended: Criterion}, RejectReason>`;
  `world::Criterion {Cost, Time, Safety}`, `Criterion::ALL` is the default order.
- `PlannedWay {by, tiles, weeks, carriage, base_fee, guards, insurance, currency, tolls: [(node,
  coins)], danger, encounter_chance, insurable, licences: [(kind, nation)], affordable}`.
- `PlayerCommand::PlannedJourney {destination, way: Criterion, order, guards, insurance}`; event
  `JourneyStarted`, then a `TollPaid` for each toll; the roll is a `TripEncounter`.
- `PlayerState.journey: Option<Journey {tiles, weeks}>`, saved for sets with territory only.
  `PlayerPlaceView` has `way`, `week`, `weeks` more and is no longer `Copy`.
- Config `journey.cost_tolerance` (50) and `journey.danger_tolerance` (10), in permille.
- `world/way_search.rs`: `WaySearch`, `recommend`.

**Choices**

- The cheapest way is the cheapest by what is paid, the rounding of the whole way included. Ties go
  exactly by the other two criteria in the player's order. That is why the order to set off carries
  the `order` of the quote: with another one a tie could pick other tiles.
- The licence is asked inside the search: without it the player is offered the best ways that need
  none, for instance off the road over the border. `licences` names those the way uses, which the
  player has. `NoLicence` comes only when no other way exists.
- The recommendation compares cost without guards and insurance (they depend on the choice, not on
  the way) and the danger of the tiles, before cargo value and guards. Of two ways with the same
  tiles the first is named, in the order cheapest, fastest, safest.
- Goods count at the prices of the destination for guards, insurance and the encounter, as in
  `Travel`. The base fee is due once for the way, also past a settlement (free movement: again after
  each).
- `Travel` stays as it is for land too. The client should use the journey over land and `Travel` for
  water. The loss, claim and premium code of `Travel` is shared (`TripRisk`, `pay_premium`).
- Refused in scenarios until stage 6 (see there: it is accepted now).
- A quote for an uninsurable way has insurance 0; the order with insurance is refused.

**Checked:** 300 random grounds against all their ways, 3 orders, 3 loads; the bill to the last coin;
the pass against the tolls met one by one; weeks; waiting; both outcomes of an encounter with the
claim; save and load on the way. On the full-size `next/` set one search took at most 2.5 ms
(36 pairs and loads; before the last clean-up of the search, which offers more labels).

**Not checked:** `NoLicence` for a place that only the road reaches, tolls in another continent's
coin on one land, the guild discount. `web/` knows neither the event nor the command.

**After the review,** three tests more: `a_place_over_the_water_has_no_way`,
`free_movement_after_a_journey_starts_anew`, and in the test of the encounter the loss evidence,
which changes when cargo is lost and only then. The loader joins all settlements of a continent by
road, so "No way over land" cannot arise from a data set; the test floods a column after the start.

**Stages 4 and 5 together:** `a_road_built_changes_the_next_quote_and_no_journey_under_way`. While
the road is under way the quote stays; once `BuildRoad` is finished the same tiles are cheaper and
safer. A journey under way at that time keeps its arrival and its way and pays nothing more.

## Stage 6: the scenarios on tiles (code part)

**Built**

- `PlannedJourney` and `journey_quote` work in a scenario. `WalkTiles`, `tiles_in_reach` and
  `WaitOnRoad` stay refused (`ScenarioUnsupported`).
- A scripted raid strikes a planned journey over its stretch, with the loss, evidence, claim and
  guards of today (`TripRisk::meet`). `PendingRaid::is_on(routes, way)` reads the stretch.
- `ScenarioRules.untold_raids: Vec<UntoldRaid {stop, raid}>` is new, see "stop at the warning".
- `scenario_play` (`go`, `hop`) and the scenario tests send the player by planned journey.
- Texts: the order of scenario 1 and the intro of scenario 3 name the city to stop at; the README tells
  raids, `PlayerAt` and movement anew. No amount, seed, week or mark changed.

**Choices**

- **`Travel` in a scenario** is refused, and so is `trip_quote`, on a set whose land rows have tiles
  (`RouteTable::on_tiles`). It stays for a set without tiles: no planned journey exists there, and the
  player could not move at all.
- **By sea a scenario allows nothing.** This follows from the line above, since only `Travel` crosses
  water. It closes the sea row `k0n0r0c0` to `k0n1r1c0` past the warning and the raid of scenario 3
  without a change of the data. No shipped scenario needs a ship.
- **"Over that stretch"** means that the way holds, in order and without a gap, the tiles of the table's
  entry *between* the two cities (the whole entry, ends too, if fewer than two tiles lie between). "The two ends in order"
  would miss long journeys: on the full map they pass beside the city tile, for instance from
  `k0n0r0c0` to `k0n1r0c1`. The other direction and another road are not struck. The entry is the present one, so a
  road built later moves the raid with it.
- **Stop at the warning.** `PlayerAt` never holds in passing, so one journey to the last city would skip
  warning and raid, in scenario 1 as in scenario 3. Now a journey over a stretch is refused as long as an event with
  `PlayerAt(x)` still holds a raid there; the refusal names `x` ("Stop at .. first and ask about the
  road ahead.", argument `node`). The fallback week opens the road too. A player who already stands at
  `x` when the scenario starts waits one week.
- **Roads only (not in the brief; accepted by the lead).** In a scenario a journey keeps to the roads.
  Licences are checked at the gate of a road, so the search offers a way off the road over the border
  when the licence is missing; that would lead round the licence, the toll and the raid, and random
  encounters are off. The lesson "buy the international licence first" would be gone. Free play is as before.
- **Watched places** needed no change: `PlayerAt`, deliveries and `BackAt` ask whether the player stands
  there at the end of the week.

**Scenario 3, the shortage of week 12: it now starts after the arrival.** Every journey takes the week
of its order and its weeks on the way. With the licence bought in week 1 the player is in `k0n1r0c1` in
week 7 with one stop (measured), and in week 9 hop by hop as the driver goes (counted from the same
measure); with six hops it was week 13. So the player can sell at the common price for three to five
weeks before the shortage, and the lesson (hear of the shortage on the road, sell into it) does not hold.
**Proposal, not applied (the lead keeps week 12 until the play-throughs):** `Week(12)` to `Week(6)` in `s3_licences_abroad.ron`; week 6 is on the road in
both cases. The words "The week-12 shortage" in its comment follow. Nothing else needs a change: the
shock lasts 30 weeks, so it reaches the end of the scenario either way. Moving it also changes the
profit, so the mark is to be judged with it.

**After the review (PASS)**

- A script whose raid lies on no road (by sea, or a way that leaves the road) is refused at the start on
  a set with tiles: "No road from .. to .. for a raid." Scenarios 1 and 3 still start on the full set.
- With one tile between the ends that tile alone also matched the way back; the whole entry counts now.
- New tests: that check; the opposite direction (four tiles and one tile between the ends); a journey that enters
  neither end city; the fallback week; both previews leave the raid armed. Of the journey past the end cities: it
  **is struck** when it holds all the road between them (the choice above, which stops a long journey from
  skipping the raid), and is not struck on a stretch with fewer than two tiles between.

**Open for the retelling after the merge**

- **A stop at a village passes by the warning and the raid**, since the stretch must be held whole and
  parallel roads exist (found by the reviewer). Scenario 3: `k0n0r0c0` to `k0n1r1c1v3` to `k0n1r0c1` in
  3 weeks, never on tile (68,31): no refusal, no warning, no raid. Scenario 1: `k0n0r1c1` to
  `k0n0r1c0v0` (or `v4`) to `k0n0r1c4` in 2 weeks. Candidates: places the script keeps closed until the
  warning; journeys that end only at cities and at places the script names; reading the stretch by its
  two ends.
- **One closed way refuses the whole quote** (`views/journey.rs` asks `way(..)?` three times): if only
  the cheapest way runs over the stretch, the command accepts the fastest, but the view shows none. For
  the client refit.

**Languages.** The translations are in `web/src/i18n/scenario/*.ts`, keyed by the English text, and
nothing under `web/` changes before the client is refitted (W21). Until then these texts have no
translation: scenario 1 intro, order, offer, warning; scenario 2 listing price; scenario 3 intro, warning. The
client also still sends `Travel`, which a scenario now refuses, so **scenarios cannot be played in the web
client before the refit**.

**Checked**

- `tests/scenario_journey.rs` on the small map: the journey accepted, free movement and `Travel` by land
  and sea refused; roads only; the raid with and without guards, before its stretch and beside the road;
  a place reached after a journey of two weeks or more; the closed road until the warning.
- On the full set without prehistory, once, by a probe that is not kept: scenario 3 from the licence to `k0n1r0c1`
  (warning at `k0n1r1c1`, guards beat the raid off, dialog abroad) and the refusals of scenario 1.
- After the last merge: fmt, clippy, 420 tests of scenarios, commands, trips, tiles, saves, licences.

**Not run:** the play-throughs (long gates) and their marks for profit, the full suite, the
`stock_market` tests, `web/`.

## Repair: the claim on a lost warehouse

`9b9eea10`: `MoveCargo` out of a warehouse under claim, its end, and the player's list of goods
(`views::cargo`) count only lots without a title. Red before.

## Open

- In a warehouse the player owns, a lot titled `Facility(f)` counts in the company's inventory;
  moving it into the cart takes it out without an entry. For the statistics work after the merge.
- For the client: an order is searched again when it runs, so the client quotes again after each
  queued order.
- For the client: `tiles_in_reach` has a new signature, `(ctx, walked: &WalkTiles, guards)`.

## Checks

- On the joined tree: fmt and clippy clean; 463 tests of `fes-sim` passed (commands, views, works,
  roads, projects, world tables, saves and the neighbours above), without the `stock_market` tests.
  No failure where stages 4 and 5 meet.
- After part 3: fmt and clippy clean; 336 tests of `fes-sim` around it and all 162 of `fes-data`
  passed. With the repair of the claim 251 of 252 passed;
  `stock_market_views_cover_every_continent_and_nation` ran into the time limit of 300 s,
  also alone. Without the limit it passes in 392 s; `origin/claude/m3-waste` takes 393 s on the same
  machine, so the time is that of building its shared start, not of this package.

- After the review follow-ups: fmt and clippy clean, 152 tests (the ones above and their
  neighbours) passed. The lines below are from before.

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
