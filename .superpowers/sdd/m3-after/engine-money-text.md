# Order M: engine texts that name money

Branch `claude/engine-money-text` from `origin/rust-port` `f06f9280`. Model: Opus, no subagents. No number, price or save format changed.

**Result.** Engine prose names money in gold and silver. Every figure in the scenario prose agrees with the engine's own number divided by 100. Two texts of the engine printed an amount at run time: the contract texts and one bond refusal. Both use the new formatter.

## M1: the formatter

`Money` in `engine/fes-sim/src/money_text.rs`: `Money(160_000)` prints `1,600 gold`. It takes `SILVER_PER_GOLD` from `fes_data::money`. Tested: 0 `0 silver`, 30 `30 silver`, 99 `99 silver`, 100 `1 gold`, 5,030 `50 gold 30 silver`, 160,000 `1,600 gold`, 123,456,789,005 `1,234,567,890 gold 5 silver`, and amounts below 0.

Used in:

- `scenario/contract_text.rs`: `{reward}` and `{paid}` now carry their units, so a scenario text adds none.
- `commands/bonds.rs`: "The issuer may owe only ... more." It printed raw silver without a unit.

## M2: every changed text, old and new

The client's lookup sees the text after the engine has filled it in, for the two contract lines. Filled examples follow the table of each.

### `data/scenarios/s1_first_venture.ron`

Line 6. Engine: `start_coins` 50000.

```text
old: Start in k0n0r1c1v0 with 500 coins and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.
new: Start in k0n0r1c1v0 with 500 gold and an empty cart. Buy cheap {produce} here, then take it to k0n0r1c1, one week away. A buyer in the town will soon ask for 6 {hand_tools}, sold in the town. Your first sale pays at least 1.5 times what you paid. After that sale, normal market prices apply.
```

Line 17. Engine: `NetProfit(100000)`.

```text
old: Earn 1,000 coins of net profit.
new: Earn 1,000 gold of net profit.
```

Line 27. Engine: `reward` 160000, printed by the formatter.

```text
old: Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward} coins. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.
new: Deliver {qty} crates of {good} to {dest} by week {deadline}. Promised reward: {reward}. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.
```

Line 43. Engine: printed by the formatter.

```text
old: Delivery complete. Promised {reward} coins; you received {paid} coins.
new: Delivery complete. Promised {reward}; you received {paid}.
```

Filled in, as the client receives them:

```text
old: Deliver 6 crates of {hand_tools} to k0n0r1c4 by week 16. Promised reward: 160000 coins. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.
new: Deliver 6 crates of {hand_tools} to k0n0r1c4 by week 16. Promised reward: 1,600 gold. The goods are sold in the town k0n0r1c1; then stop at k0n0r1c0 on the way to the destination.

old: Delivery complete. Promised 160000 coins; you received 160000 coins.
new: Delivery complete. Promised 1,600 gold; you received 1,600 gold.
```

An amount may have two parts ("50 gold 30 silver") or be "0 silver", so a client that matches the delivery line must accept more than one number for each amount.

### `data/scenarios/s2_shares_and_bonds.ron`

Line 12. Engine: `start_coins` 1000000.

```text
old: Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.
new: Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.
```

Line 19. Engine: `NetProfit(50000)`.

```text
old: Earn 500 coins of net profit.
new: Earn 500 gold of net profit.
```

Line 20. Engine: `NetProfit(100000)`.

```text
old: Earn 1,000 coins of net profit.
new: Earn 1,000 gold of net profit.
```

Line 24. Engine: share price 12,600 to 15,400, held by the test `workshop_row_is_the_toolsmith_in_its_town`.

```text
old: The tool workshop in k0n0r1c3 offers shares for about 140 coins each. A large order may be coming. Buy shares now, or keep your cash.
new: The tool workshop in k0n0r1c3 offers shares for about 140 gold each. A large order may be coming. Buy shares now, or keep your cash.
```

Line 27. Engine: `coins` 600000.

```text
old: The k0n0r1c3 workshop has won 6,000 coins of orders. Its cash and share price rise.
new: The k0n0r1c3 workshop has won 6,000 gold of orders. Its cash and share price rise.
```

Line 30. Engine: `per_share` 1000.

```text
old: The workshop pays 10 coins for each share you hold.
new: The workshop pays 10 gold for each share you hold.
```

### `data/scenarios/s3_licences_abroad.ron`

Line 16. Engine: `start_coins` 3000000; `license.international_price` 30000.

```text
old: Start in k0n0r0c0 with 30,000 coins. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 coins. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation's licence for {solith_jewellery} before you sell.
new: Start in k0n0r0c0 with 30,000 gold. Buy {solith_jewellery} here and sell it in k0n1r0c1, where it is scarce. First buy the international trade licence here for 300 gold. Stop at k0n1r1c1 on the way, then travel on through k0n1r1c0 and k0n1r0c4 to k0n1r0c1. There, buy that nation's licence for {solith_jewellery} before you sell.
```

Line 26. Engine: `NetProfit(100)`.

```text
old: Earn your first coin of net profit.
new: Earn your first gold of net profit.
```

Line 27. Engine: `NetProfit(300000)`.

```text
old: Earn 3,000 coins of net profit after licence costs.
new: Earn 3,000 gold of net profit after licence costs.
```

### `engine/fes-sim/src/commands/bonds.rs`

```text
old: The issuer may owe only 5030 more.
new: The issuer may owe only 50 gold 30 silver more.
```

### `data/scenarios/README.md`

The samples follow the new form, and one sentence says that an amount brings its own units.

## M3: left as they are

- "coins" for money in general: "Not enough coins." and its kin in `commands/`; "Your final wealth includes coins, deposits, ..." (`s2`, line 12).
- Startup diagnostics that print raw silver with "coins": `scenario/mod.rs:165`, `scenario/rules.rs:177`, `agents/start/balances.rs:185`.
- The Korean labels of the statistics tables. They name the unit "주화" (coins) over raw silver: `stats/office.rs` (259, 291, 293, 315), `stats/bond_evidence.rs` (371 to 397), `stats/macro_accounts/release.rs` (281).

**An amount without a unit.** In prose only the bond refusal, now repaired. In the tables, the rows of `stats/cash_tables.rs` name what was paid ("임금 지급") without a unit, and `views/statistics.rs` hands the client the unit `coins` for a value in silver.

## Checks

- `cargo fmt` and workspace clippy with `-D warnings`: clean.
- 111 tests (scenario, contract text, formatter, `fiscal_state`): passed. Five tests that pinned an old text have the new one. The contract, S1 text and bond tests were seen failing before the change.
- Not run: `scenario_s1`, `_s2` and `_s3`, which play the full-scale world (long gate). The text pinned in `scenario_s1.rs` is covered by the new quick test `the_first_scenario_names_its_reward_in_gold`, which reads the shipped file. The share price of S2 line 24 rests on its existing test, not run here.
- `web/` still holds the old English lines as lookup keys (`web/src/i18n/scenario/*.ts`) and in two tests; not touched. No wasm leftover met in the files changed.
