# Package D: research and rights (Tasks 13 to 17)

| Task | Code | Report |
|---|---|---|
| 13: bars, houses and projects (R3 to R6, R9, R13) | `67a299aa` | `task-13-report.md` |
| 14: who holds the right, and what it brings (R10 to R13) | `5ee5d6ac` | `task-14-report.md` |
| 15: what owners research (R8) | `0037ee60` | `task-15-report.md` |
| 16: the state's part (R7) | `f2196e38` | `task-16-report.md` |
| 17: the use of a right abroad (R14) | `859ed285` | `task-17-report.md` |

Base: `5e25a9d9`, guild package G as of `be38efc8` merged into this branch. Model: Opus. No rule and no value of the plan or the spec was changed.

## Joining it into `rust-port`

I have merged nothing since; I wait for your word. A trial merge with `rust-port` at `a0a66e95` (not kept, not built) gives **one conflict, in a comment**:

- `agents/production/upkeep.rs`, above `pass_on_dividends`. This branch moved the part about the kept share and the state down to the new `pay_out`, so
  its two lines are the right ones: "Every group passes on its part of the week's dividends. `group_dividend`: what its outside holders left each group".
- **Statistics section:** 28 here, 27 on `rust-port`. No collision as it stands.
- **`views/eras.rs`** (lines 40 and 54 on `rust-port`) shows `royalty_permille: 0` and counts with `Terms::PLAIN`. Rights cost something now, so what the
  view shows is wrong as soon as one is sold. I did not touch it, as ordered.

## Your points

1. **`pass_on_dividends` and decision 36:** the payout takes its share of the net royalties after the tax, and the repaired split applies to it
   (Task 14). The gross sum is nowhere the base.
2. **What a group can spare:** `Account::Group(g).spendable`. An owner other than the player keeps its opening reserve on top; a state gives from
   `state_excess`; a workshop pays a royalty from what it holds after wages, never on credit.
3. **Guild entry, plots, licences:** asked as before. A method that opens by research or by a bought use only answers `may_use`.
4. **"Nothing changes"** with eras (1, 1), 26 weeks: checked at the end of Task 14 as ordered, equal but for the new section. **Not repeated after Tasks 15
   to 17.** Since then the research section of such a world has grown from 32 to 40 bytes, all zero, and a test holds that.

## Decisions for the lead

The lists stand in the five reports. These change what a player sees:

- Who uses a right free of charge at home does so abroad too, also when it is kept (17, point 1).
- A workshop that comes to an owner without the use goes on and pays the first nation that sells; if nobody sells, it owes nothing (17, point 2).
- An owner looks at its best node alone and waits a year if it cannot pay the first year (15, point 1).
- A state that was alone on a node and is ahead stops until the owner has passed it (16, points 2 and 3).
- A node filled by the gift alone belongs to nobody and is free at once (14, point 7).
- Research articles name the nation, not the node (13, point 4).

## What the reviewer should look at twice

1. `economy/settlement/across.rs`: quote and payment use one formula, and the exchange's fee goes to the tax books. `carry_out` counts on a quote of the
   same moment.
2. `agents/research/royalties.rs`, `Dues`: who owes under which right, at home, abroad and after a change of owner.
3. `agents/income_tax.rs`: tax and payout on the calendar year just ended.
4. The loading of the section `agents.research`: every list is checked against the world.
5. The order of the research week (`agents/research.rs`), which the report of Task 16 lists.

## Checks

- Own tests of each task passed; fmt and clippy (all targets, all features) are clean on `859ed285`.
- With neighbours: 173 of 173 (13), 1450 of 1451 (14), 544 of 544 (15), 1027 of 1027 (16), 1280 of 1281 (17).
- **The one failure**, both times: `stats::write_guard_tests::cash_fields_have_no_direct_runtime_writes`, at `agents/regional_guilds/names/carrying.rs:73`.
  It is guild package G's; the repair `82b45551` is on `rust-port`. I have not seen it pass together with this package.
- Rules broken on purpose: 6, 9, 10 and 23 in Tasks 13, 14, 16 and 17. In 16 and 17 each one is caught by a test; in 13 and 14 they were broken in one run.
  In Task 15 none was broken; its eight world tests failed before the code.
- In Tasks 13 and 14 the tests were not written strictly before the code.

**Not run:** the whole suite, a longer world, the full map. How often owners research, sell and buy in a played world has not been measured.

## For later

- Task 21: the plot of a closed house stays used; `CoinRoute` is ready for it.
- Task 22: the owner's look (`prospects`) needs a door for the player's group; a list of bars, houses, rights and uses comes with its view.
- `production/upkeep.rs`, `pay_owner`: a dividend goes one to one between two coins if workshop and owner have different ones. I found no way in the game to
  that state (Task 17, "Seen on the way"), but a later rule could open one.
- For the balancing: with the placeholders nobody in the sample world starts tools of era 2 by itself (Task 15), so the state opens the trunk.

## For the client's builder

Commands: found, raise, start and stop a research house and its project, `SellRight`, `BuyUse`. Events: `NodeFinished`, `EraEntered`, `PatentKept`,
`RightSold`. Four article kinds (bytes 15 to 18). `Shut::Kept` as a reason why a method is shut. The cash tables have one more row, royalties.
