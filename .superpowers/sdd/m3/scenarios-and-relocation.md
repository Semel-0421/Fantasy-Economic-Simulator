# Scenarios S2 and S3, and coins that buy nothing in a move

Branch: `claude/relaxed-rubin-2zlkts`, from `9021eb8e`. The order named `claude/m3-scenarios`; this session may push only to its own branch. No pull request.

One commit for each repair. The scenario commit is the second one.

## 1. Scenarios

### What the design says about naming a facility

Nothing fixes a row number on purpose.

- `specs/2026-11-04-rust-web-port-design.md` 5.4, 5.5 and section 11 leave the scripted events, targets and numbers to the builder.
- `plans/2026-11-10-plan6-scenarios.md` gives `CompanyNews(..)` and `Dividend(..)` without a rule for the name.
- `plans/2026-11-15-economy-flow.md:253` expects the row to move ("and S2 if its row or numbers moved").
- Only `data/scenarios/README.md` said "Companies are facility row numbers". It is rewritten.

### The rule now

- **A company** is `(node: "k0n0r1c3", kind: "toolsmith", level: 1)`, `level` optional (`FacilityKey`, `scenario/defs.rs`). `Keys::facility` finds the open row once, when the player arrives, and the effects keep that row. None or several fail the build with a message that names the key.
- **The start stock** is `(maker: "goldsmith", good: "solith_jewellery", units: 8)`. The start market offers at least `units`. What its shelf lacks comes from the shelves of the makers of that kind on the continent, the nearest first. The maker stays the owner until the player buys, and no unit is made. Too few units fail the build, as before.

The start stock is not named by one town, against the letter of the order. Every goldsmith town has two goldsmiths, and one named shelf is what broke. By the scenario's own header the pieces come from a maker's shelf; there is no text for a grant at the start, and a grant would make goods.

### S2

- Today's `k0n0r1c3` has one toolsmith, level 1, row 435, with 100 shares and a cap of 49, as the texts say.
- Its price did not fit the texts. The player arrived in turn 24, two weeks before a quarter opens. The price then fell from 249 to 152 gold in two weeks, more than the 60 gold the orders add, so buying as the text advises lost money (golden play: 553 gold of profit, target 1,000).
- **Changed numbers:** `warmup_weeks` 4 to 6, so that the player arrives as the quarter opens; the text's price from "about 130" to "about 140 coins", which is the price when the player reads it. Orders, dividend, coupon and objectives are as they were.
- The golden play buys 20 shares, not 6.

### S3

- No town of the player's nation has a piece of `solith_jewellery` on its shelf at arrival. The three pieces of row 285 were gone, and so were the nine that used to lie in the start town. A new name alone would not have repaired it.
- The makers of the other nations of the continent held 16 pieces of middle grade.
- The foreign market now buys about one piece a week: with 12 pieces, 9 were sold in 30 weeks. The scenario offers 8 and the golden play carries 8.
- `scenario_restore` expected 6 sold where `scenario_s3` expected all 12, for the same play. Both now expect the whole cargo.

### For the balancing

- S3 is far too generous: with 12 pieces the golden play earned 38,583 gold (targets: a first coin, and 3,000). The first piece sold for 24,079 gold. The shortage of 2,800% was set for other prices. Left alone: it is balancing.
- The licence of `k0n1` for this good costs 17,200 gold. The texts name only the trade licence, 300 gold, which is right.
- After balancing, check S2's price again: `workshop_row_is_the_toolsmith_in_its_town` compares it with the text (10% either way).

### What `web/` needs (not touched)

The translations are found by the English text. One sentence of S2 changed, so `web/tests/scenario-i18n.test.ts` fails until every file in `web/src/i18n/scenario/` has it. In each, the key and the translation of "The tool workshop in k0n0r1c3 offers shares for about 130 coins each. …" need 140 for 130. The number may move again at balancing, so once after it is enough.

## 2. Coins that buy nothing in a move

- `quote_fill` gave nothing for coins that buy less than one coin, and `preflight` then stopped the move. Now the move completes, and the exchange keeps the rest as its fee: the old currency's international reserve receives it, as `FxFee`.
- **Why not the company's account:** `plans/2026-12-11-intermediation-and-transport.md`, "Headquarters relocation and recovery", demands "sufficient destination reserves for the entire conversion" and that the payroll currency switches at completion. No text names a rest below one coin. The company has one account, in the currency of its seat. The only account in the old currency is the wallet of the move, which ends with it, and `relocation/saved.rs` refuses a wallet with coins and no move.
- The fee is not linked as a foreign flow: a flow with only a paid side would count as unmatched in the statistics between group members.
- **Tests:** `coins_that_buy_nothing_do_not_stop_the_move`, for the wallet, the account and both.
- **The property test** (`partnership/property_tests.rs`, in the other session's directory; the order asks for this edit) no longer hands out the 10 coins. Without them alone it still passed on the old code, because it did not meet the case in silver. It now sometimes leaves the company one coin before the move, and counts the rests. Both tests fail on the old `cash.rs` and pass on the new.

## 3. Checks

- **All 23 tests of `scenario_s1`, `s2`, `s3` and `scenario_restore` in the `long` profile pass**, run by name with optimisation level 3 and debug assertions on. In the plain test build (level 1) this container is too slow: single tests passed the hour at which `long` stops them. The three `restored_world_matches_for_a_year_*` ran outside nextest for the same reason (85 to 95 minutes each, side by side).
- Neighbours in the default profile (scenario, relocation, partnership, exchange, remote sale, preview, tax): 361 tests chosen, 359 passed. The other two, `stock_market::far_share_…` and `nation_without_a_capital_branch_…`, ran into time limits here and pass in the optimised build. They build a full-scale world and touch none of the changed code.
- `cargo fmt --check` and clippy (workspace, all targets, all features, `-D warnings`) are clean.
- Not run: the full suite, `web/`.
- Old state: S2 and S3 failed on the base as `step-2-2-silver.md` records. `a_company_is_named_by_what_it_is` and the shelf test use the new format, so they cannot run on the old code.
