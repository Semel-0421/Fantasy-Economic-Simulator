# Task 2 report: what is finished and what is in trade

Commit `14f845cf`, parent `913c7a58` (the report of Task 1; its code is that of `7e205274`).

## Checks

| Check | Result |
|---|---|
| Tests first | `eras_shut` did not compile before the code: 8 errors, all of them the names this task brings |
| `cargo nextest run -p fes-sim --all-features` | in the package gate |
| Package gate `cargo nextest run --workspace --all-features` | 3602 run, 3602 passed (2 slow), 97 skipped, 730 s |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1) | every section equal, two new ones, table at the end |
| Each guard taken out by itself | 24 of 25 are noticed by a test, the other one saves time only, see below |

Not run: `fes-golden check` (suspended).

The guard no test notices is the early return in `consume_cell`, with its twin in `wish_survey.rs`: a resting cell has a
demand of 0, so nothing is bought there with or without it. Six guards were not noticed at first (`need_of`, the state's
`known_types`, `dearest_good`, the merchants' vehicle order, their start vehicle, the goods of villages); each has a
test now and is noticed. Those tests were written after the code and were seen to fail with the guard taken out.

## Every loop over the types, and what was decided

Guarded by `GameDatabase::start_types()` (era up to `db.era()`): `start/demand.rs` `def_infos`; `facilities.rs`
`FacilitySpawn::new`, `spawn_exclusive`, `spawn_missing`.

Guarded by `research::may_found` (any method open; the cheap form of `usable`): `investment.rs` `new_types` and
`uses_of`; `subsidies.rs` `dearest_good` and `producer_of`; `state_projects.rs`, three loops through one function,
`known_types`; `commands/facility.rs`.

The loops of the review that are not in the plan's list:

| Loop | Decision |
|---|---|
| `start/history/effects.rs:107` (boom) | guarded with `may_found`, for the group and the nation of the region |
| `economy/mining_rights.rs:257` | no guard: a table by type, read only for facilities that stand |
| `stats/office/metal_year.rs:208` | no guard: reads what standing facilities have made |
| `stats/office/metal_year.rs:255` | a test |
| `scenario/script.rs:93` | no guard: finds the type a written script names; the script's author decides |
| `order_system.rs:38` (`made_goods`) | takes the era up to which methods count, see ruling 3 |
| `production/lines.rs` (`add_type`) | no guard: the recipe of a facility that stands |

Also looked at: `production/lines_cache.rs` compares static data (no guard). `start/spawn.rs`, `start/balances.rs` and
`groups.rs` are in the plan's list and unchanged: the first two follow the placement that `def_infos` feeds, the third
reads only facilities that stand.

## Rulings

1. **Sold within its week.** A unit delivered and bought before the doors are looked at leaves no stock. A resting
   cell keeps `deposited_owned`, which is saved, so the door counts it too. Test
   `a_unit_sold_in_the_week_it_came_opens_the_door_too`.
2. **Bids of workshops.** A resting cell takes no price step, so `input_bid` would pile up until its door opens and
   then push the first price. It is cleared where the step would have been. Part of
   `a_shut_good_keeps_its_price_and_nobody_asks_for_it`.
3. **`made` stays beside `in_trade` in `Ask.units`.** The plan has `in_trade` in its place. `in_trade` is by base
   good, but today's rule is by grade: only furniture of mid grade is made, and only that is ordered. Without `made`,
   households would order the other grades too and (1, 1) would change. So both are asked, and `made_goods` takes an
   era: the last one held for orders, the one in use for the start.
4. **The four readers** ask `MarketStore::need_of(good)`: the good's `base_demand`, or 0 while it is not in trade.
   `good_base_demand` cannot serve, since it is 0 for goods made to order. `at_anchor` takes good and need as a pair.
5. **`apply_eras` writes only what changes.** It runs after every read of the sections, which a preview does too.
   Writing every good each time undid what three existing tests set by hand; no test was changed for it.
6. **The vehicle order.** `MerchantVehicleSystem` orders no vehicle whose good is not in trade; not in the plan's
   list.
7. **The door of a good made to order** asks no node: the open workshop is the proof. It reads `def.method(db.era())`
   until Task 4 gives each facility its own method.
8. `good_in_trade` is 1 in a bare `MarketStore`, so that unit tests on a bare store stay as they are. One fixture,
   `stats/prices_tests.rs`, also fills `good_full_demand` now.

## Changed calls in tests

`producer_of` in `subsidies_seed_tests.rs` and `weigh_new_facilities` in three test files of `investment/` take the
owner's nation or group (-1). What they assert is unchanged.

## Test worlds that differ from the data

- `wagon_world`: the cartwright begins with its method of era 2, because no facility stores its own method before Task
  4.
- `nobody_orders_a_shut_good_made_to_order`: furniture and the joinery are moved to era 2; the data hold no good made
  to order of a later era that households buy.
- `a_boom_builds_no_unknown_type`: the types of era 1 are made state-owned, so that only later ones are left to
  choose.

## For later tasks

- `production/lines.rs:324` sells an output at the place itself when somebody there uses it, households or a facility,
  and otherwise looks from the place above. While a good is shut no household counts as a user; when its door opens
  the lines are built once more, as Task 8 expects.
- While its good is shut, a workshop's quarterly plan is `forecast_min_plan` of its capacity. A cell without a maker
  still has a full plan, which is what a founder reads. So the first maker starts small once a quarter has passed
  before its first batch; Task 8 should look at that.
- `Tools/v44/native/src/business.rs:143` lists the uses of a workshop with `may_stand` and will show unknown ones in a
  world with later eras until Task 24. The engine refuses them.

## Nothing changes

26 weeks at eras (1, 1), seed 42. Compared with **both** `72d93487` (before the package) and `7e205274` (Task 1): the
two comparisons agree in every row, so one table stands for the whole package so far. `sample`: the sample world with
the flat start, with 1 and with 8 workers (equal to each other too). `free`: `data/free` as shipped, 8 workers. The
sections are read back from the bytes of `sim.save()`, so `stats.history` is among them. No section is left out.
`agents.eras` (which goods are in trade) and `agents.research` (which nodes are finished; no node is held at (1, 1))
are new. No other layout changed.

The helper, built as an example of `fes-sim` and thrown away:

```rust
//! Throwaway: every section of the save of a world after some weeks, one file each.
use fes_data::{database::GameDatabase, FileDataSource, MapDef};
use fes_sim::SimulationBuilder;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [world, weeks, seed, workers, out] = args.as_slice() else {
        panic!("world weeks seed workers out")
    };
    let dir = match world.as_str() {
        "sample" => fes_core::testing::flat_free_data_dir(),
        _ => fes_core::testing::free_data_dir(),
    };
    let source = FileDataSource::new(dir);
    let db = GameDatabase::load(&source).unwrap();
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, seed.parse().unwrap())
        .with_default_modules()
        .unwrap()
        .workers(workers.parse().unwrap())
        .build()
        .unwrap();
    for _ in 0..weeks.parse::<u32>().unwrap() {
        sim.advance_week().unwrap();
    }
    std::fs::create_dir_all(out).unwrap();
    let (_, sections) = fes_save::read_save(&sim.save()).unwrap();
    for section in sections {
        let mut bytes = section.version.to_le_bytes().to_vec();
        bytes.extend_from_slice(&section.bytes);
        std::fs::write(format!("{out}/{}", section.key), bytes).unwrap();
    }
}
```

Bytes: the section with the four bytes of its version.

| Section | sample, 1 worker | sample, 8 workers | bytes | free | bytes |
|---|---|---|---|---|---|
| agents.asset_markets | equal | equal | 4806 | equal | 4806 |
| agents.auctions | equal | equal | 376 | equal | 28 |
| agents.bank_shares | equal | equal | 112 | equal | 112 |
| agents.banks | equal | equal | 64 | equal | 64 |
| agents.bill_room | equal | equal | 108 | equal | 173 |
| agents.bills | equal | equal | 20 | equal | 20 |
| agents.bonds | equal | equal | 2980 | equal | 136 |
| agents.cargo | equal | equal | 1452 | equal | 1694 |
| agents.contracts | equal | equal | 1679831 | equal | 2414701 |
| agents.custody | equal | equal | 800 | equal | 1136 |
| agents.demand_forecast | equal | equal | 131296 | equal | 131296 |
| agents.development | equal | equal | 2944 | equal | 2944 |
| agents.eras | new | new | 61 | new | 61 |
| agents.facilities | equal | equal | 13352 | equal | 17602 |
| agents.finance | equal | equal | 962 | equal | 1578 |
| agents.fund_units | equal | equal | 828 | equal | 726 |
| agents.fund_venture_shares | equal | equal | 64 | equal | 52 |
| agents.funds | equal | equal | 920 | equal | 1256 |
| agents.groups | equal | equal | 2194 | equal | 3087 |
| agents.guidance | equal | equal | 48 | equal | 48 |
| agents.guild_memberships | equal | equal | 12 | equal | 12 |
| agents.income_tax | equal | equal | 5329 | equal | 6689 |
| agents.input_store | equal | equal | 11947 | equal | 20053 |
| agents.known_quotes | equal | equal | 644 | equal | 644 |
| agents.labor | equal | equal | 104 | equal | 104 |
| agents.land | equal | equal | 440 | equal | 440 |
| agents.licenses | equal | equal | 16 | equal | 16 |
| agents.loans | equal | equal | 36 | equal | 36 |
| agents.margin | equal | equal | 8 | equal | 8 |
| agents.merchant_genetics | equal | equal | 224 | equal | 224 |
| agents.merchants | equal | equal | 10824 | equal | 10824 |
| agents.migration | equal | equal | 304 | equal | 304 |
| agents.money_orders | equal | equal | 36 | equal | 36 |
| agents.nobles | equal | equal | 620 | equal | 620 |
| agents.npc_loans | equal | equal | 5020 | equal | 520 |
| agents.orders | equal | equal | 1444 | equal | 3094 |
| agents.player | equal | equal | 57 | equal | 57 |
| agents.policy | equal | equal | 219 | equal | 219 |
| agents.private_banks | equal | equal | 6854 | equal | 9752 |
| agents.purses | equal | equal | 4 | equal | 4 |
| agents.receipts | equal | equal | 20 | equal | 20 |
| agents.requests | equal | equal | 1446 | equal | 8634 |
| agents.research | new | new | 12 | new | 12 |
| agents.share_capital | equal | equal | 28896 | equal | 21809 |
| agents.share_income | equal | equal | 36 | equal | 36 |
| agents.shares | equal | equal | 712 | equal | 232 |
| agents.ship | equal | equal | 13 | equal | 13 |
| agents.short_licences | equal | equal | 38 | equal | 38 |
| agents.shorts | equal | equal | 28 | equal | 28 |
| agents.standing_crops | equal | equal | 3968 | equal | 7214 |
| agents.term_buckets | equal | equal | 3532 | equal | 5668 |
| agents.term_deposits | equal | equal | 10722 | equal | 36001 |
| agents.term_funding | equal | equal | 5260 | equal | 276 |
| agents.trader_loans | equal | equal | 612 | equal | 612 |
| agents.ventures | equal | equal | 210 | equal | 210 |
| core.clock | equal | equal | 16 | equal | 16 |
| core.turn_opening | equal | equal | 10 | equal | 10 |
| economy.coinage | equal | equal | 548 | equal | 548 |
| economy.credibility | equal | equal | 1328 | equal | 1328 |
| economy.currency | equal | equal | 104 | equal | 104 |
| economy.fiscal | equal | equal | 608 | equal | 608 |
| economy.fresh_groups | equal | equal | 15564 | equal | 15564 |
| economy.household_cash | equal | equal | 56312 | equal | 56312 |
| economy.household_hoards | equal | equal | 324 | equal | 324 |
| economy.households | equal | equal | 1160 | equal | 1160 |
| economy.markets | equal | equal | 222196 | equal | 273269 |
| economy.metal_flows | equal | equal | 116 | equal | 116 |
| economy.mining_rights | equal | equal | 494 | equal | 584 |
| economy.modifiers | equal | equal | 8 | equal | 8 |
| economy.player_hoards | equal | equal | 64 | equal | 64 |
| economy.treasure | equal | equal | 10040 | equal | 10040 |
| economy.week_demand | equal | equal | 52524 | equal | 52524 |
| stats.history | equal | equal | 1202844 | equal | 2783106 |
| stats.merchant_exits | equal | equal | 148 | equal | 158 |
| world.history | - | - | - | equal | 228 |
| world.roads | equal | equal | 8 | equal | 8 |
| world.start_mark | equal | equal | 8 | equal | 8 |
| world.tile_roads | equal | equal | 1932 | equal | 1932 |
| world.works | equal | equal | 228 | equal | 228 |
