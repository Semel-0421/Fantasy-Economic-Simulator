# Task K1: the bill (BM1)

## Built
- `buildings.csv` in both data sets: the eleven kinds with price, weeks, levels, weight and bill as in K-l. The six old kinds leave price and weeks empty; a value there is refused, because their keys in `config.csv` hold.
- `fes-data`: `Buildings` and `BuildingDef`, read after `harvest.csv`. Refused: shares that do not add up to 1000, an unknown good, a good twice, an unknown, double or missing kind, a price or week under 1 for a new kind, a weight outside 0 to 1000, levels under 0.
- `config/buildings.rs`: the 14 keys of the plan in both `config.csv` (placeholders). The price cap is at least 1000, the idle weeks at least 1.
- `world/works/site.rs`: `Bill`, `Site`, `bill_of`, `needed`, `wage`, `can_step`, `promised`. Nothing calls them yet.

## Decisions
- `Site` holds the price and the weeks it was begun at, and `promised` stands on `Site`, not on `Bill`. So a site keeps its terms when a key of the data changes between save and load, and the treasury can take off what is promised without the database.
- `BuildingDef::is_known` is false when a good of the bill is of a later era than the world starts in (K-j). A set without the file has no kinds; a set whose tiles hold roads must have all eleven.
- The 14 rows stand in the middle of `config.csv`, after `state.max_per_node`, to keep them away from the rows the second stream adds.

## Goods of the kinds of today (point 1 of the order)
Cut stone, lumber, brick, furniture and hand tools are of the first era in both sets, and both sets start in it. Every bill of road, paving, highway, harbour, farmland and mine is known; a test holds this for the eras 1 to 4. No bill was changed.

## Older tests touched
- `fes-data/tests/database.rs`: the list of definition files has `buildings.csv`.
- `fes-data/tests/catalogue.rs`: the file is compared between the two sets.

## Checks
- `cargo nextest run -p fes-data --all-features`: 195 tests run, 195 passed, 0 skipped.
- `cargo nextest run -p fes-sim --all-features site_bill`: 6 tests run, 6 passed.
- `cargo fmt --check`: clean. `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, other tests of `fes-sim`.

## For the next tasks
Units and the cap go by `base_price` of the Mid grade. The second stream's `good_usual_price` is not used.
