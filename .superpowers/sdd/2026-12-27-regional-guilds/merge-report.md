# Report: merge of `claude/guild-a-moved` into `claude/relaxed-rubin-2zlkts`

Merged: `29517b3d` into `dbbdd847`. A true merge with two parents, no rebase, no force.

**Please look at these first**

1. **How it was merged.** The two sides hold many of the same commits by cherry-pick, so git's own base (`49cd18e7`) gave 47 conflicts, most of them a commit against itself. I gave the merge a base that already holds the shared commits: 23 conflicts were left, all listed below. Everything else is the automatic result, checked line by line against both sides: nothing lost, one thing doubled (`impl FromIterator<NewFacility>`), removed.
2. **Luxury tax: no path deducts it twice, none forgets it.** The table is below, with one test for each way.
3. **An uneven thing I left:** guild dues count a shop's sale with the luxury tax in it and an order's sale without it. Dues are 0.2 %; no coin is made or lost. Say if you want one of the two.
4. **`local_rule` stays at one number, 2.** v1 on `rust-port` holds 18 columns with P4b's `set_aside` and `farm`; v2 is those and my `tax_year` and `tax_last`. `every_column_is_saved_under_one_version` saves and loads all of them and refuses v1.

**Conflicts in code** (under `engine/fes-sim/`)

| File | Kept | Why |
|---|---|---|
| `agents/contract_system.rs` | mine, on `good_usual_price` | `anchor_price` is a free function since package D; the price it reads is the era's |
| `agents/facilities.rs`, `facilities/founding.rs` | yours | `at_start` with the method of the start, `change_use` with a method |
| `agents/facilities/founding_tests.rs` | yours and my two tests | types and dues of a new guild came with C and D |
| `agents/groups.rs` | mine | `insurance_guild` is gone since package B, trips ask `GuildOffers` |
| `agents/regional_guilds.rs` | yours, with what later packages added | `books`, `types`, the type of a new guild, `is_placed` |
| `agents/module.rs` | both | `add_eras` and `add_books` |
| `agents/start/spawn.rs`, `investment.rs`, `local_rule/{works,farm}.rs`, `state_projects.rs`, `state_projects/on_land.rs`, `subsidies.rs`, `commands/{facility,places}.rs` | yours | methods, plots and the repairs of P4b |
| `agents/merchants/system.rs` | mine | imports of packages B and E |
| `tests/{input_store,lord_farm,lord_works,method_change}.rs` | yours | `Place` moved to `tests/common/place.rs`; my change of its `post` (`least::open_entry`) went there |
| `tests/{main,merchant_guild}.rs` | mine | more modules, the case of step 1 |

`db.starting_method` is read nowhere any more; each change of use sets the method, then `method_turn`.

**Luxury tax and company tax**

| Way | What the goods record holds | Noted as withheld | Test |
|---|---|---|---|
| shop | price with the tax | yes, by P4b | P4b's `withheld_tax_tests` |
| order, maker's own output | reward less tax | no | `company_tax_of_a_maker_counts_the_luxury_tax_once` |
| order, a load that arrives | reward less tax | no | `company_tax_of_a_load_counts_the_luxury_tax_once` |
| order, a merchant's trip | reward less tax | no | `company_tax_of_a_merchant_counts_the_luxury_tax_once` |
| order, a flow | the price of the source; the flow bears the tax | no | `company_tax_of_a_flows_source_knows_no_luxury_tax` |

The player pays no company tax. Orders of facilities bear no luxury tax. The four new tests share `testing/company_tax.rs`.

**Checks**

- By name, the places in conflict and their neighbours: 380 run, 378 passed; 332 run, 329 passed; 131 run, 130 passed. The two and one of the three were my new tests, whose scene was wrong. The other three are older tests, below. After the repairs: 27 run, 27 passed; 38 run, 38 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- Client: tests with `guild` 2 run, 2 passed; `fmt` and `clippy --tests -- -D warnings` clean. The build warns of three engine methods that only tests use (`sale_unit_price`, `ResearchTree::finish`, `WholesaleBids::at`); they are the same on `claude/guild-a-moved`.

**Older tests touched, all three because the sample world moves otherwise now**

| Test | Why it was red | Change |
|---|---|---|
| `money_commands::withdrawal_leaves_the_tax_on_the_years_profit` | its city is discontented by then and lets collect 847 of 1,000 | sets the figure to 0 |
| `systems_finance_b::income_tax_takes_ten_percent_...` | the merchant it finds has coins at a bank, which count as profit and pay first (R14) | takes a merchant with all coins in hand |
| `requests_town::a_town_does_not_ask_for_a_preserved_good_nobody_wishes_for` | it read the wishes after the week, the town reads those before; preserved food came to a shelf in between | reads them before the week |

`makers_answer`: its helper builds a `RecipePlan` in the new form; the assertions are the same.

**Not run:** the whole suite, the full map, the client's other tests, `fes-golden check` (suspended).

**Older tests that may turn red:** those that step the sample world and then look for a row that fits (`investment`, `credit`, `stock_market`, `seasons_*`, `systems_*` other than `finance_b`). The three above are of this kind: a merchant with coins at a bank and a discontented city are common now. `campaigns::foreign_trade` of the client stays red by the approved rule W3.
