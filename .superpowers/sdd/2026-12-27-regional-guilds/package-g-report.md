Report of package G

# Package G: names and seals (Tasks R15 and R16)

| Part | Code | Report |
|---|---|---|
| R15: names and seals (PN1 to PN3, PN6, PN8) | `e25b1525` | `task-r15-report.md` |
| Three tests that R15 left red | `8e796690` | `task-r16-report.md`, "Repair of R15" |
| R16: what a name is worth (PN4, PN5, PN7) | `79d47522` | `task-r16-report.md` |

The repair of package P6 (`5a8a71b4`) lies before R15 on the same branch.

## The path of a name

Once a year the guild with the largest exports gets it. The maker's books say what share of a batch is sealed; the seal lies in the lot and moves with it. Who carries a sealed unit out of the region pays its maker a part. Outside, households buy it from what all their other wishes leave, and noble houses take it before the same grade without a name; both pay the premium. After two weak years the name is lost and every seal in the world goes.

## Your points

1. **The premium is part of the price.** One payment, one goods record, and tax and commissions from the whole amount; company tax deducts the luxury tax once. `name_tests.rs` holds the sum, for a seller at home and abroad and for an agency. The base is `Asked` in `economy/name_demand.rs`; there is no switch in the data.
2. **The method a workshop really runs** is what the seal reads, not the recipe of the start era.
3. **No coin and no good made or lost:** R16 plays a quarter and compares all coins each week. R15 tests what a maker is paid and compares all coins over one week with sealed goods in a cart; a longer count with payments to makers in it is not tested. The seal is a mark on units and never counts any.
4. **Saves:** the raised versions stand in the report of R15; R16 saves nothing new. A seal of a name not in force, on another good or of a workshop that does not exist is refused.
5. **No file grew over 1,000 lines**, and none that was over grew.

## Decisions for the lead

- **Placeholders for the balancing:** all `name.*` keys. The charter fee is 0.
- **Small places want no name** (R16, point 3): a tenth of under 10 units a week is rounded down to 0.
- **Few sealed goods at the start** where barrels are needed (R15, point 1).
- **Nobody plans with a name:** the trip search of merchants counts neither the premium (R16, point 5) nor the maker's part (R15, point 5).
- **Ordinary buyers take named units at the shelf price** once the others are gone (R16, point 4).

## What the reviewer should look at twice

1. The table "The ways a lot can go" in the report of R15: a way that drops the mark, or puts it on other units.
2. `agents/purses_systems.rs`, `settle_sales`: it runs twice a week now, once with the necessities free of tax and once without.
3. `pricing/foreign.rs`, `ExchangeRoom`: taken out of the clearing pass and used by both. The ordinary pass must reserve as before.
4. `economy/house_demand.rs`, `take`: the coins left after the named units go to the unmarked ones of the same grade.

## Checks

- R15: 957 of 957 with its neighbours, then 123 of 123. R16: 375 of 375 with its neighbours after the last change; `fes-data` 197 of 197.
- Saves, views and `web_fixtures` after both tasks: 180 of 180.
- In each task rules were switched off once, and the tests of those rules failed.
- fmt and clippy (all targets) clean.
- Native client (`journey.rs` changed in R15): the tests `guild` 2 of 2 and `journey` 1 of 1, fmt and clippy clean.

**Not run:** the whole suite, the full map, any longer run of the two sets. How many names a played world gives, and what they bring, has not been measured.

## Older tests that may turn red

- Tests that compare hashes of the sample world over years, and `economy_health`.
- Tests that pin the version of a saved section: I ran those of the contracts, the markets, the receipts, the stores, the orders and the guild books. Three had been missed in R15.

## For the client's builder

`SettlementView.names`, the maker's part in the quotes of a trip and of a walk, and `discontent` (R9) have no screen, and `contract.md` 3.7 does not list `names` and `discontent`. The words of a name are the client's: region and good.

`rust-port` is not merged. I wait for your word.
