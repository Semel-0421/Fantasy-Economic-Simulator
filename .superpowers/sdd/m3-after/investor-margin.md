# Order H: the margin an investor reckons with

Branch `claude/investor-margin` from `origin/rust-port` `f06f9280`. Model: Opus, no subagents. Paths under `engine/fes-sim/src/`. Code: `85a43509`.

**Result.** H1 to H3 are done. In five years the flat start founds one primary more and one tertiary less, from week 209 on; the living start does not change. H4: no judged site read an input cell out of reach.

## H1: the margin

- **Outputs.** `unit_margin` prices each output, and the higher grade of a quality aid, at the market `OutputMarkets::find` gives, less that market's road charge per unit (`OutputMarkets::net_price`). It used the nearest market and no charge.
- **What the buying code charges for inputs** (`input_sources`, used by `production/job/purchase.rs`): the nearest market in reach that carries the recipe's own grade charges nothing, even when it is not the facility's node. Every other source pays the road from the facility's node, per unit.
- **Inputs and aids.** The margin takes the price at that free market (`lines::input_price`). If no market in reach has the own grade, it takes the first other source with its charge. If there is no source at all, a missing input makes the margin 0 (the type cannot run) and a missing aid means the run without aid. Both counted as free before.
- **`wanted` still leaves the charge out.** Its price test (output at or above the anchor price, `Docs/GDD/03_Decisions.md:1081`) asks whether the market is short of the good. That is a fact about the market, not the maker's income, which the margin now covers. Taking the charge off there would change a decided rule and refuse projects that pay.

## H2: a change of use

`uses_of` judges each new type with the node as it is after the change: the present type's inputs out, the new type's in (`GoodsUsed::after_change`). `wanted` and the margin of the new use both read that. What the facility earns now is still reckoned with the node as it stands.

## H3: the guard

`a_change_of_use_moves_the_market_asked` in `investment/margin_tests.rs`. With the `read_uses` line taken out of `repurpose` it fails.

## H4: inputs out of reach (report only)

| | Flat | Living |
|---|---|---|
| Sites asked | 3226 | 3520 |
| Sites that reached the input test | 2193 | 1745 |
| Of the sites asked, reading an input cell the facility could never buy at | 0 | 0 |
| Of the sites asked, whose first source is another grade than the recipe's | 0 | 0 |

The repair would be small: in the input loop of `wanted`, take the cell from `market_in_reach(node, node, good)` instead of `find_nearest_market`, and refuse when there is none. On this map it changes nothing. Even without it, a type with an input out of reach is no longer built, as its margin is 0.

## Five years, small set, seed 1

"Before" is a build of `f06f9280`.

| | Flat, before | Flat, after | Living, before | Living, after |
|---|---|---|---|---|
| Founded: primary / secondary / tertiary | 15 / 5 / 14 | 16 / 5 / 13 | 2 / 9 / 47 | 2 / 9 / 47 |
| Expanded | 2 | 2 | 5 | 5 |
| Changed use | 0 | 0 | 0 | 0 |
| First week that differs | | 209 | | none |

No change of use happened in either start, so H2 and H3 rest on their tests alone.

## Tests

New, in `investment/margin_tests.rs`:

- `the_margin_is_the_towns_price_less_the_road`, `an_input_out_of_reach_earns_nothing`, `a_change_of_use_is_judged_without_the_present_inputs`: failed on the old code.
- `the_higher_grade_is_priced_at_the_town`: rewritten along with the repair; failed when the old pricing was put back for a trial.
- `a_change_of_use_moves_the_market_asked`: H3 above.

Changed: `make_grain_dear` in `seed_tests.rs` also makes grain dear where the farm sells it, since the village price no longer decides.

## Open

1. A producer decides about its aid by list prices without the road charge (`Lines::aid_gain`); the margin compares net of the charge. The two can differ only where the higher grade sells at another market than the normal one, or where a quantity aid pays by less than the charge on the units it adds.
2. The margin leaves out what `build_lines` multiplies: the specialty of the node and the state's land level. As before.
3. The two callers named in the report of G (`input_store.rs` `local_market`, for unused inputs and the warehouse of a closing facility) still use the nearest market.

## Checks

- `cargo fmt` and workspace clippy with `-D warnings`: clean.
- 200 tests of `fes-sim` (investment, production, offer, forecast, seed): 199 passed. The one failure was a test's own price set-up; after its repair the 33 investment and lines tests passed. The full suite was not ordered and not run.
- The counts come from temporary prints in a separate worktree; nothing of it is committed. No golden records, no bench, no long run. No wasm leftover met. No save change, nothing for the client.
