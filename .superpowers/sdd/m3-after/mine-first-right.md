# Order R: a mine made later buys its first right at its founding

Branch `claude/mine-first-right`. Model: Opus, no subagents. Paths under `engine/fes-sim/src/`. Code: `fb7016b1`.

**Base.** Started from `origin/review/w4r-head` `823364f3`, because `rust-port` did not hold the renewal repair yet. `rust-port` `7bca84bb` holds it now and is merged in (`c0bac003`, no conflict); the checks below ran again after that merge.

**Result.** Every path that makes a coin-metal mine after the start now pays the fee of the first right in the same step, and the mine digs from its first week. In five years no such mine is founded, before or after, and both starts give the same 260 weeks: only the tests show the new behaviour.

## The paths

| Path | Where | Who pays |
|---|---|---|
| Investor's founding | `agents/investment.rs` `found` → `found_facility` | the group |
| Investor's change of use | `agents/investment.rs` `repurpose` | the group, through the facility |
| Boom of the prehistory | `agents/start/history/effects.rs` → `found_facility` | the group |
| State project on farm land | `agents/state_projects.rs` `open_facility` | the nation's reserve |
| Subsidised producer | `agents/subsidies.rs` `open_producer` | the nation's reserve |
| Player's change of use | `commands/facility.rs` `RepurposeFacility` | unchanged, see below |

- The order named the first two. The other three were found in the search and follow the same rule.
- The boom counts as "later": `set_up_rights` runs once, when the world is built and before the prehistory, so a boom's mine got no free right either.
- A state project may pick a coin-metal mine as its "farm", since the test is a primary type that is not state-owned. Its fee leaves the reserve and comes back to the same reserve.
- Changed since by order R2 (`mine-first-right-2.md`): on the two paths the reserve pays, no coin moves for the fee.

## How it works

- **One set of first costs.** `FirstCosts` (new, `agents/production/first_costs.rs`) holds the first seed and the first right: `quote`, `total`, `buy`. All five paths use it or its two parts.
- **The purchase is the existing one.** `quote` now works on a site, so a mine that does not stand yet can be priced. `first_fee` is that quote. `grant_first` goes through the same code as `grant`.
- **No right, no mine.** With no nation, or with none of the quota left, the type drops out of the choice. A state project already under way waits and tries again each week, as it does for seed.
- **Ranking.** The fee is part of the cost in the cash test, in the payback test and in the comparison between projects.
- **The term counts from the first week the mine works, not from the week of the purchase.** Investment runs in the first week of a year, after the year's shares were given out and the week's digging was done. Counted from the purchase, the mine would lose a week of its term, and its share for the whole year would be 0. The boom's mines stand before the week's work, so theirs counts from that same week.
- **A mine that changes its metal** gives up what is left of the old right and buys a new one.
- **Coins.** The fee moves once, to the account a bought right pays. The coin total is unchanged in the tests.
- **Saves.** Nothing new is remembered; no new save version.

## The player's new mine today

A player gets a coin-metal mine by buying one, which keeps its right, or by changing the use of a facility. The changed one has no right and digs nothing until the player gives the order `BuyMiningRight` and the facility holds the fee. If the facility was a mine of the other metal, that order is refused as too early in the week of the change, because the old right is only cleared the next week.

## Mines without a right in older saves

Nothing was changed for them. They stay idle and, in the published data, never close:

- Closing after losses needs `facility.close_loss_years`, which is 999 in `data/free` and `data/fullscale`.
- An idle mine pays no wages. Its group fills its cash up to the working need each week, so it does not go bankrupt either.
- Tried on the metals test world, with the right taken from one NPC mine: from 50,000 coins it stood at 20,000 after two years and was still there after nine. From 1,000,000 it paid the rest out as dividends and was at 20,000 within a year. Its count of loss years stayed 0.

It would buy a right only if its cash reached the fee, and nothing brings it there.

## Tests

Ten new ones. Nine were seen failing on the old code first; the year's-end test was added after the code and was not. They cover the investor's founding with the cash and without it, the change of use with the cash and one coin short, the ranking, no quota left, a mine founded in a year's last week, a change of metal, the boom, the state project and the subsidy.

Checks after the merge: fmt clean, workspace clippy with `-D warnings` clean, 317 tests passed (investment, metals, mining, seed, subsidies, state projects, history, facility basis). The full suite was not run.

## Five years, `data/free`, seed 1

`data/free` is used because the small set has no coin metal. "Before" is `823364f3`, "after" is `fb7016b1`, both without the merge of `rust-port`.

| | Flat, before | Flat, after | Living, before | Living, after |
|---|---|---|---|---|
| Coin-metal mines at the start | 6 | 6 | 9 | 9 |
| Founded later | 0 | 0 | 0 | 0 |
| Of those, digging | – | – | – | – |
| Weeks that differ, of 260 | | 0 | | 0 |

Investors looked at a coin-metal mine 59 times (28 flat, 31 living). Each time the test whether the market wants the good said no, before any cost was counted.

## For the lead

1. **The renewal is not in the ranking.** A right lasts 5 years and the payback limit in `data/free` is 8 years, so the fee falls due again inside the time the investor reckons with. It is counted once, as ordered. Spreading the fee over its term in the weekly gain would be a new rule.
2. **Merge with order H.** `claude/investor-margin` (`85a43509`) is not in `rust-port` and conflicts with this branch in two places of `agents/investment.rs`. Imports: keep both sides, without `buy_seed`. `weigh_uses_of`: keep the fee lines and take `self.facility_gain(&site, def, 1)`.
3. **Client.** The event `MiningRightGranted` now also comes in the week a mine is made, from the five paths above. No command or view changed.
4. No wasm leftover was met.
