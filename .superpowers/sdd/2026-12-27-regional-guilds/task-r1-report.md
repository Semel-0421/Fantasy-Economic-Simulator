# Task R1: One guild per region and trade (CG1-CG3, MG1, MG4)

## Until R2 is in

**The player can join no guild and use no hall.** A guild's row now has its region as `node`, and joining, the hall, the member's discounts and the licence recommendation still compare with the player's city. R2 changes them. `money_commands` stands red for that reason (it looks for a guild at a city).

## Who reads a guild row by its place

| Place | What it asks | From now on |
|---|---|---|
| `groups.rs` `GroupTable::found` | which guilds a world opens with | both kinds, by region (`opening_guilds`) |
| `groups.rs` `insurance_guild` (`commands/travel.rs` premium and claim), `merchants/system.rs` `refresh_insurers` | who insures a trip from here | merchant guild |
| `subsidies.rs` `guild_of`, `open_producer` | is there a guild for the new producer | craft guild, by the main trade of the type (before: the trade of the subsidised good) |
| `credit/secured.rs` `available_lender_cash`, `finance_consignments` | who lends on these goods | craft guild of the pledged good in the market's region |
| `credit/secured.rs` `lends_bills_in` | is the holder a guild of this nation | both, unchanged |
| `credit/secured.rs` `payment_place` | is the holder at the issuer's place | both: a guild is there in its whole region (not in the plan's list, see below) |
| `merchant_membership.rs` | whom does a merchant join | merchant guild, else the richest company of the nation |
| `policy_system.rs` `guild_speaks` | who speaks for this facility | craft guild of a member |
| `policy_system.rs` `gather_groups` | who lobbies with its cash | both, unchanged (Q-a) |
| `dispositions.rs` | who has a style | merchant guild only |
| `views/settlement.rs` | which guilds does the place show | both, of the region |
| `stats/disclosure.rs` `contacted_groups` | whose books may the player see | both, of the region of the player and of the player's facilities |
| `stats/visibility.rs`, `stats/account.rs`, `stats/regional.rs`, `stats/news.rs`, `finance_system.rs`, `bond_desk.rs`, `tax/scope.rs`, `upkeep.rs` | nation, continent or currency of a row | both, unchanged: right for a region too |
| `commands/places.rs` `guild_check` and hall, `commands/travel.rs` `member_here`, `commands/licenses.rs` `member_of_trade`, `balance_sheet.rs`, `bank_seizure.rs`, `cargo.rs`, `stats/inventory.rs`, `carriage/dispatch.rs` `holder_node` | member or hall at the guild's city | **R2** |
| Native client: guild desk in `services.rs`, `atlas.rs`, `bridge_tests.rs`, `region_tests.rs` | guild at the player's place | not touched; the desk shows no guild until the client asks for the region |

## Style of a guild

Only merchant guilds are drawn a style. A craft guild has `NO_TYPE`, the view shows no line for it, and a save that gives it a style is refused.

## Built

- `agents/regional_guilds.rs` (new): `guild_region`, `trade_of`, `GuildIndex`, `member_of`, `opening_guilds`, and `is_craft_guild` / `is_merchant_guild` of `GroupTable`. `GuildIndex` replaces three lookups (`first_guilds` with its check by scan, `guild_index`, the loop of the insurers).
- `config/regional.rs` (new): `config.regional`, so far `guild.merchant_start_permille` (300), in both `config.csv`.

## Decisions

- `GuildIndex` is built by each pass that needs it and kept nowhere, so nothing has to be rebuilt when a row is added.
- The rest of Q-b's division stays with the merchant guild, so the sum is exact.
- A trade worked only in a village that belongs to no city gets its guild (CG1) with 0 coins: such places brought no start coins before either.
- **`payment_place`:** a guild of the region takes a bill without the post office, as a guild of the same city did. Else every bill of a craft guild would pay a collection fee.
- **The voice counts members only** (CG2): state enterprises, and a player's facility without the fee, no longer add jobs to a guild. Before, every facility of the city did.
- `trade_of` asks the starting recipe. The loader already holds every type to one first good in all eras.

## Tests

New: `tests/regional_guilds.rs`, the eight of the plan and six more (by-product, bounds of the key, no post office within the region, insurance from every place, settlement, books); one unit test for the voice in `policy_system.rs`.

Changed, each because it stated the old rule:
- `systems_finance_c.rs` `every_group_joins_…`: the merchant guild of the region instead of the richest guild of the city.
- `dispositions_types.rs`: a style only for the merchant guild.
- `merchant_membership.rs` `v09_…` and `travel_claim_tests.rs`: the guild is found by region.
- `fes-data/tests/dispositions.rs`: the new key must stand in both files.

Gone with the code they checked: `first_guilds_match_the_row_scan`, `guild_index_matches_reverse_scan_after_group_changes`.

## Checks

- `cargo nextest run -p fes-sim --all-features regional_guilds dispositions_types every_group_joins v09_owned a_craft_guild_speaks the_players_unpaid_claim`: 26 tests run, 26 passed.
- `cargo nextest run -p fes-data --all-features both_files_state`: 2 run, 2 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- The tests were written before the code and failed as a whole, because the module was missing; they were not seen failing one by one. The unit test for the voice came after the code.

Not run: any other test, the whole suite, the full map, any week-by-week run.

Older tests that may turn red: `money_commands` (above, until R2); tests that follow a sample world over many weeks, since guild coins, lenders and lobbying moved (`systems_credit`, `systems_finance_*`, `agents_society`, `scenario_*`, long gates).
