# Task 1: types, draws and keys

## Names of the plan on this state (rust-port `54a0b811`)

Every file and function the plan names was looked up, for all tasks. What moved:

| Plan | Now |
|---|---|
| `BondOffers` in `agents/bond_desk.rs` | `agents/credit.rs:182` |
| `quarter_premium`, `short_flow`, `AssetMarkets` in `asset_markets.rs` | `agents/securities.rs:234`; `asset_markets.rs` only uses them |
| `national_credibility.rs`, `treasure_demand.rs` | `economy/` |
| `finance_system.rs`, `production/job.rs` | `agents/` |
| `pipeline.rs` line 341 (`fiscal::close_week`) | line 345, in `finish_turn`, before `stats::finish_turn` |
| `LEAST_DEALER_MARGIN` in `markets.rs` 445, 485, 615 | defined in `fes-data/src/money.rs`; used at `markets.rs` 101, 451, 491, 621 |
| `pay_toll` in `flow_job.rs` | also in `job_coins.rs:500`; Task 7 has two sites, not one |
| fund tests | `tests/private_banks_*.rs` |

No rule of the plan was found that the code no longer fits.

## Built

- `fes-data/src/config/dispositions.rs`: `DispositionRules`, one line for each number with key, default and bounds. Refused: shares that do not sum to 1000 (the error names the keys), a negative share, a bank value outside its bounds. The bounds are constants that `POLICY_MIN` and `POLICY_MAX` now take, so there is one source.
- `agents/dispositions.rs`: `Dispositions` (section `agents.dispositions`, version 1), `draw`, `fit`, `set_style`, `style`, `households`, `house`, `ruler`. `fit` runs when the world is built and each week beside `draw_habits`.
- `form_company` founds through `found_firm`, which sets the founder's character. `succession.rs` went from 1,035 to 1,033 lines.
- `views/dispositions.rs`; `NobleState::houses` lists the nodes with a house of their own (a king's city has none).
- All keys of 7.15 in both `config.csv`, marked [Draft].

## Decisions

1. `config/parity.rs` is unchanged: it states the C# shape, and `eras`, `research` and `merchant_exits` are not in it either.
2. The thirds for firms at the start (333/334/333) are a constant in code: the plan gives them and names no key.
3. Fields by type stand in the order of the types. For `partner.markup_*` that is cautious, normal, bold, the order of the merchants' personalities, and not the order in 7.15.
4. How a place's households invest is not in the view: neither V1 nor V2 names it.
5. A firm founded after the week's draw leaves the rows it skips marked as undrawn. They have no type until the next week's draw. The mark is saved.

## Checks

- 11 tests in fes-sim (6 in `dispositions_types.rs`, 5 beside the code), 4 in `fes-data/tests/dispositions.rs`: all pass.
- The tests were written before the code but first run with it. To see that they can fail, four faults were put in (founder's style not set, rows drawn again, load check off, firm's style shown): 5 tests failed, every fault in at least one. Then the faults were taken out.
- fes-data whole and the tests of the touched code (groups, hiring, succession, bank shares, houses, saves, views): 823 passed, 0 failed.
- `cargo fmt --check` clean; clippy with `-D warnings` clean.
- No older test was changed.

## Not checked

The whole suite, and 1 against 8 workers: both after Task 3, as ordered.

## Repairs after the review

1. **A closed firm showed its founder's style.** The view now decides by what may be shown: wholesaler, trade bank and guild with their style, trading company and carrier with `None`, every other kind no line. Test: `a_firm_that_closes_takes_its_founders_style_with_it` (carrier, then estate, then closed).
2. **A style the kind does not have passed the load.** It is refused after the load, where groups and types can be read together (`styles_are_sound`, called with the other checks of `read_sections`): 2 for a wholesaler or guild, any style for a kind without a choice, more styles than groups. An estate and a closed company may keep their founder's. Test: `a_style_its_kind_does_not_have_is_refused_at_load`.

Both tests failed first. Types, saves, successions and closings: 351 passed; format and clippy clean.
