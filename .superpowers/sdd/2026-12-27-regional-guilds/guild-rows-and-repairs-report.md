# Guild rows, repairs of guild package A after review 1, the eleven red tests

| Commit | What |
|---|---|
| `dbe67f43` | A craft guild comes with the first workshop of its trade |
| `4efb610e` | its type in the same step (belongs to R7 and R8) |
| `c2990bd8` | Repairs of guild package A after review 1 |
| `7d067793` | A trip asks its two guilds, not all (belongs to R12) |
| `19418d12` | Tests that state the guilds' coins and the owner's habit |

**Please look at these first**

1. **The start sum of `open_producer` is left as it is.** The state still pays `KIND_GUILD`'s sum to a guild that comes with its aid; a guild that comes any other way starts without coins. The payment now goes to the company, the family and the guild by name, not to all rows between `before` and `end`; only the order of the rows changed. `a_new_trade_founds_its_guild_once` checks the sum as before.
2. **The state's own works bring a guild too**, as on the first day, though they are no member of it.
3. **`insurance_guild` is gone on this branch** (R12 put `trip_insurer` in its place). Behind R2 its body becomes `groups.merchant_guild_of(guild_region(nodes, node)).unwrap_or(-1)`, and `groups.rs` no longer needs `GuildIndex`. `merchant_guild_of` is in the repairs commit.
4. **The guild rows do not go onto `5bb75d0c` by themselves**: the era change rewrote the same places. In conflict are the two changes of use (`investment.rs`, `commands/facility.rs`) and the three foundings (`investment.rs`, `subsidies.rs`, `state_projects/on_land.rs`), beside imports and the rows of the first day. Everywhere the base's row and method stay; only the call becomes `founding::found` or `founding::change_use`, the latter with the method. Beware of the name: the base has an `eras::founding` of its own.

**Built, guild rows**

- `facilities::founding` is the one way into the table in play: investors, houses, projects of the state, aid for a producer, a change of use by a group or the player. `FacilityTable::push` and `turn_to` are private.
- The new row gets its place in `BankState::group_custody` in the same step. In a week the pipeline did that after the commands; a command applied by itself left the claims one row short.
- Nothing is founded where `guild_region` gives -1, nor for a type without outputs.

**Built, repairs**

1. `gather_facilities`: the guild speaks for each member, the player's workshop without a company included; only the part of the owner needs a group. `member_of` gives None for `OWNER_BANK`. No later task of mine needs it otherwise.
2. A facility at level 0 is left out, for its group and its guild. Closing pays its cash out, so nobody's worth changes.
3. `opening_guilds` drops places without a region. The sum for a trade goes only to guilds that exist.
4. `GroupSystem::on_loaded` refuses the four cases (`GroupTable::is_placed`, and the memberships).
5. `merchant_guild_of` looks for one row. The client reads the goods for a hall only where the player stands at a hall of that guild.

**The eleven**

| Test | Cause | Now |
|---|---|---|
| three of `credibility_custody`, `fiscal_state`, two of `private_banks_events`, `private_banks_fund` | A, as you read it | `common::fiscal::without_spare_coins` before the coins of the test |
| `stock_market::forced_buy_back…` | Neither A nor B. The test lifts the price to 4 times the share's plain worth. The deposit, 2.5 times the sale price, falls short of that only if the share was sold under 1.6 times its worth. After 30 weeks it stood at about 1.65, so the deposit paid for all: 339,432 against 337,200 | sold at the plain worth |
| `metals_smith` | B | every owner uses the aid; the tuples are out, the rule is in |
| `methods` | B | the buyer stands before the first run, both of one habit |
| `aid_tests` | C | nothing done |

None of the three causes you named for "Question" showed: no guild lent what a claim of the week needed, no coin was made or lost (`assert_conserved` stands in three of them), and a guild at a region counts for custody.

**Tests**

New: `founding_tests.rs` (11, two of them for this order), `policy_system.rs` (3), `merchant_guild.rs` (4), `regional_guilds.rs` (1).

| Older test changed | Why |
|---|---|
| `input_store` | founded a workshop through the table |
| `a_craft_guild_speaks_for_its_members…` | shares its scene with the new ones |
| `consignment_bills` (helper), `receipts/lien_tests` (helper) | a second merchant guild in a city: they now use the region's own |
| the ten above | see the table |

The other helpers that add a guild (`auction_rule_tests`, two of `tax/weekly`, `merchant_facility_demand`, `merchant_membership`) stay: they are green.

`credibility_custody.rs`, `fiscal_state.rs` and `stock_market.rs` were over 1,000 lines and grew by 4, 1 and 2.

**Checks**

- Guild rows and repairs, red first: 64 run, 10 failed, all new ones and for the reason meant. The save after a command failed on `claims_fit`.
- Then those, `regional_guilds`, `merchant_guild`, `policy_system`, `consignment_bills` and every user of a changed helper or a helper that adds a guild, with the first day (`start::`): 227 run, 227 passed.
- The eleven on this branch: 9 red before (`stock_market` and `aid_tests` were green here), 11 of 11 after. With the whole modules and all users of `drain_buyers`, whose body I shared: 241 run, 241 passed.
- **On `5bb75d0c` itself:** all eleven red before. With the test commit alone 10 green. With the repairs (two small conflicts in `regional_guilds.rs`), the test commit and `9448eb6a`: the eleven and the repaired places 64 run, 64 passed. The guild rows were not in that tree.
- Client: tests with `guild` 2 of 2, fmt and clippy (`--tests`) clean. Its `clippy --all-targets` needs the built `dist` and was not run. Engine fmt and clippy clean.

**Not run:** the whole suite, neighbour suites, the full map, the client's other tests.

**Older tests that may turn red:** any that sets up a facility of a bank or a closed one and counts votes; any save with a guild in a city (`tests` that add `KIND_GUILD` at a city and load).

**For the next task:** the vault comes now, as ordered.
