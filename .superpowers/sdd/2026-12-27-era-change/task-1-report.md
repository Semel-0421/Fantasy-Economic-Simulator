# Task 1 report: methods, eras and the tree in the data

Commit `7e205274`, parent `72d93487` (the branch with `origin/rust-port` `8efb7343` merged in).

## Checks

| Check | Result |
|---|---|
| Tests first | `facility_eras`, `eras`, `research` did not compile before the code (E0599: no `load_eras`, `methods`, `techs`) |
| `cargo nextest run -p fes-data --all-features` | 181 run, 181 passed |
| `cargo nextest run -p fes-sim --all-features` | 3348 run, 3348 passed, 96 skipped (730 s) |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1) | every section equal, table at the end |

Not run: `fes-golden check` (suspended).

## Moved names and new readers since `405f6406`

- No file that Tasks 1 to 3 name in `S/` or `D/` has changed between `405f6406` and the parent commit. The 27 files of
  the engine that did change belong to hiring, the remote sale, the lots, the journal and `stats/save*`; no line or path
  given for Tasks 1 to 3 has moved.
- None of the changed files reads `recipe` of a type, `db.facilities` or `good.base_demand`: no new reader.
- One loop over `db.facilities` at the start is not in the plan's list and was there on `405f6406` already:
  `S/agents/start/history/effects.rs:107` (the boom of the history). Task 2 has to guard it too.

## Rulings

1. `EraSpan` stands in `D/era_span.rs`, the reading of the files in `D/tables.rs` (`Tables`). `load_eras` and
   `EraSpan::of_hash` share one order of reading, so the hash cannot part from the load. `research.csv` joins the hash
   last, whenever the file is there; a missing file that is needed is now reported before a fault in the content of an
   earlier one.
2. The whole-number keys of `config/eras.rs` and `config/research.rs` are declared once with a small macro,
   `whole_number_rules!` in `config/reader.rs`: field, default and limits in one line. The four
   `research.extra_<n>y_permille` are four fields.
3. Limits of the keys the plan leaves open: `era.row_rest_years` at least 2 (the plan's two years), the figure's floor
   at least 1, `era.basket_years` may be 0. All of them are in the hash like every other config key.
4. `eras.csv`: an era that names a machine without units, or units without a machine, is refused, and so is a machine of
   era 1. `EraScaleDef.machine` holds the good in mid grade.
5. All methods of a type up to the last era held must have recipes that can be loaded: a method with a good of a later
   era is an error of the data and names type, recipe and era.
6. `GameDatabase::trade(def)` and `category(key)` are public: the trade of a type, and the index of a trade by its key.
7. Data hash: (1, 1) plain, (e, e) as `load_at_era` had it, else once more with the start. All ten differ (tested).
   A test holds that later rows of `research.csv` do not hinder a load of era 1.
8. Tests that changed `recipe` of a type now change `methods[0].recipe`; what they assert is unchanged.

## For later tasks

- `Tools/v44/native/src/{delivery,asset}_tests.rs`: one line each now reads the method. They could not be compiled here
  (the client's dependencies are not available offline).
- The client's embedded list of data files does not hold `research.csv` yet. It is not needed at (1, 1); Task 12 or 24
  has to add it.
- `Docs/GDD/02_Data_Formats.md` describes the new columns, the new file and the new keys.

## Nothing changes

26 weeks at eras (1, 1), seed 42, commits `72d93487` (before) and `7e205274` (after). `sample`: the sample world with the
flat start, with 1 and with 8 workers (equal to each other too). `free`: the world of `data/free` as shipped, with its
history before week 0, 8 workers. No section of the world is left out. The data hash in the header of a save changes
with this task (new keys and files) and stands in no section.

The helper, built as an example of `fes-sim` and thrown away:

```rust
//! Throwaway: every save section of a world after some weeks, one file each.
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
    for section in sim.world().sections() {
        let mut bytes = section.version.to_le_bytes().to_vec();
        bytes.extend_from_slice(&section.bytes);
        std::fs::write(format!("{out}/{}", section.key), bytes).unwrap();
    }
}
```

`cargo build --release --example section_bytes --features testing`, then `section_bytes sample 26 42 1 <dir>` and so on;
the directories were compared file by file.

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
| stats.merchant_exits | equal | equal | 148 | equal | 158 |
| world.history | - | - | - | equal | 228 |
| world.roads | equal | equal | 8 | equal | 8 |
| world.start_mark | equal | equal | 8 | equal | 8 |
| world.tile_roads | equal | equal | 1932 | equal | 1932 |
| world.works | equal | equal | 228 | equal | 228 |

### Added with Task 2: `stats.history`

`Simulation::save` adds the section `stats.history` to those of the world, and the helper above did not see it. Both
commits were run once more with a helper that reads the sections back from the bytes of `sim.save()` (its text is in
the report of Task 2). All sections are equal, 76 of 76 in `sample` with 1 and with 8 workers and 77 of 77 in `free`.
Bytes, here and above: the section with the four bytes of its version.

| Section | sample, 1 worker | sample, 8 workers | bytes | free | bytes |
|---|---|---|---|---|---|
| stats.history | equal | equal | 1202844 | equal | 2783106 |
