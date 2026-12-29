# Package F: merchants use the private banks (repair, Tasks R13 and R14)

| Part | Code | Report |
|---|---|---|
| Repair: a flow can end the program with a panic | `cecd9771` | `task-r10-report.md`, last section |
| R13: price risk from real swings (MH1, MH3) | `3a9f56e1` | `task-r13-report.md` |
| R14: coins stay at the bank (MH2, MH4) | `53233c61`, `9e1385f6` | `task-r14-report.md` |

## Your points

1. **The panic.** A flow weighs a unit by the most tax a lot of any size can bear, so a source that would lose coins is not taken and the wage has a sound range. The payment is unchanged.
2. **`merchants.hedge_chance_permille` is gone** from the reader, the defaults, the parity text, both `config.csv` and the table of formats. The old C# copies under `Assets/` keep it.
3. **The free load loses its fear only in the comparison** with a request. The choice among free loads and the booked profit are untouched.
4. **Every reader of a group's own coins** is in the tables of R14: 13 lines read `own_coins`, the others read cash, each with the reason.
5. **The vault equals its claims** after each of these in a test: a trip with robbers, a bankruptcy, a failed bank, a group bought or hired, taxes and levies, a save in between. A load that breaks it is refused.
6. **No coin is made.** A deposit moves coins from purse to vault. The money totals count vaults and post, never claims.
7. **National credibility** does not see merchants' claims, neither in its figure nor in its evidence.
8. **No file grew over 1,000 lines.** `hiring.rs`, which was over, is 19 lines shorter.

## Decisions for the lead

- **Where the vault can be used (R14, point 1).** I built: only on a trip between two branches of the same bank, for vault and order alike. No claim stays behind, but on the sample map only two roads qualify, so the rule will be seen little. The wider reading: the vault also before a trip to a village of the nation, orders to any post office. This needs your word, since the plan's interface and the spec's sentence differ here.
- **A due draws on the claim (R14, point 2)**, so that the bank is no shelter from tax.
- **No move to another nation with coins at a bank (R14, point 5).**
- **A market's change is divided by the weeks of its price step (R13, point 1)**, and the swing is that of the nation the load goes to (R13, point 2).

## What the reviewer should look at twice

1. The week of a group: `take_back`, the job, `Teller::book`. `Teller::open` has to run before `JobState::take_from`, which takes the bills out of the world.
2. `draw` before a payment in `income_tax.rs`, `labor_market.rs`, `merchant_membership.rs` and `leaving.rs`: the due is measured on own coins, the payment on what is then in hand.
3. The index of `CustodyTable` when a row is removed: the last row takes its place.
4. What a load refuses (R14, "Built").

## Checks

The last run of each: repair 23 of 23; R13 66 of 66, then 8 of 8 after the last change in a test, fes-data `dispositions` 4 of 4; R14 24 of 24, then `merchant_vaults` 15 of 15. In each task rules were switched off or replaced by stubs once, and the tests of those rules failed. `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings` were clean at the end.

**Not run:** the whole suite, neighbour suites, `web_fixtures`, the client, any longer run of the two sets. R14 changed code in taxes, companies, relocation and banks whose older tests I did not run. How often merchants use cover, vault and post in a played world has not been measured.

## Older tests that may turn red there

- `private_banks_*`: rows at zero are gone and the order of rows can differ; `private_banks_long` also counts premiums.
- In `src`: the tests of `income_tax`, `labor_market`, `relocation`, `partnership`, `bond_evidence`.
- Tests that count claims, robberies, guards or orders over many weeks: `systems_merchants`, `economy_health`, `requests_reward`.
- Recorded saves, hashes and sizes of sections: `save_continuation`, `serde_roundtrip`, `web_fixtures`.

`rust-port` is not merged. I wait for your word.
