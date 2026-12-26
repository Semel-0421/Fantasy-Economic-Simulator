---
doc: SYS-TRAVEL-COSTS
title: Travel costs and tolls
status: draft
updated: 2026-12-19
related: [SYS-INVENTORY, SYS-MERCHANTS, SYS-ROUTE-HAZARDS, SYS-BANKING, DEC-007, DEC-014, DEC-017, DEC-027, DEC-031, DEC-151]
---

# Travel costs and tolls

## Purpose
Distance and borders make trade a decision rather than a reflex: a price gap is only worth chasing after
fees and tolls.

## Rules
- [Confirmed] Travel takes the route's travel turns (implemented); hard terrain adds turns and cost
  (DEC-025, SYS-ROUTE-HAZARDS). **[amended 2026-12-25, approved by the user]** From the tile map on time and charge come from the tiles: planned movement takes the total tile time rounded up once to whole weeks, and free movement spends up to one week of tile time a week (tile design, 7.3 and 7.4).
- [Confirmed] A trip costs a base fee, paid once per trip, plus a charge per cargo unit (DEC-007, DEC-017). **[amended 2026-12-25, approved by the user]** From the tile map on, free movement pays carriage with each step and the base fee once, with the first road step after a settlement (tile design, 7.4).
- [Confirmed] Every time cargo enters a node along the route, that node charges a toll (DEC-014). **[amended 2026-12-25, approved by the user]** From the tile map on a toll is charged per territory entered by road, or by a landing at a port, not per node; inside a territory and on crown waste there is none (tile design, 7.5).
- [Confirmed] The player pays the toll at departure, as a travel pass bought in advance; there is no refund
  and no turning back. A trip with goods never waits; a plain move may wait a week on the road (DEC-151). **[amended 2026-12-25, approved by the user]** From the tile map on this holds for planned movement; in free movement the player pays each toll on entry and may stop or turn on any tile (tile design, 7.4).
- [Confirmed] The toll is a share of the cargo's value: the node's base rate, plus a surcharge on goods in
  the node's own specialty categories, protecting local producers (DEC-014). **[amended 2026-12-25, approved by the user]** From the tile map on the base rate is that of the region entered, and the specialty surcharge is paid on arriving at a settlement that has the specialty (tile design, 7.5).
- [Confirmed] Cargo is valued at the entered node's market price, or the nearest ancestor market that
  trades the good (DEC-027). **[amended 2026-12-25, approved by the user]** From the tile map on the cargo is valued at the prices of the core town of the territory entered (tile design, 7.5).
- [Confirmed] NPC merchants pay the same fees and tolls (DEC-015).
- [Confirmed] Fees, tolls and trades are paid in the local continent's coin; there is no automatic
  conversion. Foreign coins come from international banks (DEC-031, SYS-BANKING).

## Formula
```
trip_cost = base_fee + cargo_units * route.cost_per_unit
          + sum over entered nodes n: value_n(cargo) * (n.base_rate + n.surcharge if category in n.specialties)
value_n(cargo) = sum(qty * market_price(n or nearest ancestor trading the good))
```

**[amended 2026-12-25, approved by the user]** From the tile map on the toll sum runs over the territories entered by road or by landing, not over the nodes entered, and weeks and carriage come from the tiles (tile design, 7.4 and 7.5).

- [Draft] The base fee and per-unit charge are paid in the departure node's coin, the toll in the entered
  node's coin (Claude's proposal, following DEC-031). Crossing to another continent with cargo therefore
  needs that continent's coins; with an empty cart the toll is zero.
- [Confirmed] Tolls go to the nation's bank reserve; base fees, per-unit charges, passage and guards are
  wages at the trip's origin; insurance premiums go to the guild (DEC-061; built in P13a).
- [Draft] Sample rates: toll 30 permille and specialty surcharge 70 permille by default, cities 50 / 100;
  base fee 2 (village routes), 5 (city routes), 20 (between continents).

## Edge cases
- Not enough coins for fees or tolls at departure: the trip cannot start. **[amended 2026-12-25, approved by the user]** From the tile map on, in free movement a step whose toll or carriage cannot be paid is refused (tile design, 7.4).
- No market up the hierarchy trades a carried good: [Draft] valued at zero (cannot be priced).

## Unity implementation notes
Implemented in P3. Since P12b every rate in a nation is the map's rate times its toll policy step
(SYS-INTEREST-GROUPS).
- `map_routes.csv` has an optional `base_fee` column (default 0); `map_nodes.csv` has optional
  `tariff_permille` and `specialty_surcharge_permille` columns, empty meaning the config defaults
  `toll.tariff_permille` / `toll.specialty_surcharge_permille` (Claude-chosen names, [Draft]).
  `NodeTolls` (world component, not saved) holds the effective rates.
- Each route is one edge today, so a trip enters one node, its destination; fee and toll are paid when the
  trip starts, the toll valued at the destination's prices (or the nearest ancestor trading the good).
- `TravelCosts.Quote(route, cargo)` is the one cost function, for the player now and merchants in P5.
  `TravelCommand` pays it up front and publishes `TripStarted`; `SimulationView.TryQuoteTrip` shows it.
- The surcharge's specialty categories come from `NodeSpecialties` (P6): a category counts when one of the
  node's specialty base goods is in it.
