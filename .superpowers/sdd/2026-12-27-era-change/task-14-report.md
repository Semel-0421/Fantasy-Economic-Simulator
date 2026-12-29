# Task 14 report: who holds the right, and what it brings

Commit `5ee5d6ac`, parent `1bb7e100`. Model: Opus.

## What was built

- `agents/research/rights.rs`: `Right` and `Rights` (holder, kept or sold, end, who is free), their beginning (R10), their end and the gift of a
  tenth a year (R13), and what happens when a holder closes (R6).
- `agents/research/patent.rs`: the choice of R11 at the beginning and at every new year, `PatentKept` and `RightSold`.
- `agents/research/royalties.rs`: `Dues` and `terms_of` (what a workshop owes), `RoyaltyBooks` (got and paid by purse and calendar year).
- The royalty is paid in `Upkeep::run` (decision 35) and counts in the worth of a workshop, in founding, changing, investing, growth and the reserve
  of farms (decisions 32 and 36). `TransferKind::Royalty` stands at the end of its list; the cash tables, the journal and the macro accounts know it.
- `income_tax.rs`: the tax of decision 36 on the calendar year just ended, then the owners' share through `pass_on_dividends`.
- Command `SellRight { nation, tech }` for the player (decision 34).

## Names and lines that differ from the plan

| Plan | Now |
|---|---|
| all in `rights.rs` | three files: `rights.rs`, `patent.rs`, `royalties.rs` (limit of lines, one matter a file) |
| test helper of Task 13 inside `research_houses.rs` | moved to `tests/common/research.rs`, since Tasks 14 to 17 share it |
| section `agents.research` | stays at version 1, as the constraints say: its layout grew, and no released save holds it |
| statistics section, version 27 | 28: the cash tables have one row more. **A repair of guild package G that also raises it would collide here** |

`agents/regional_guilds/names.rs:110` asks `may_use` with no group; that is right as it stands (an owner without a group holds no right).

## The questions of the order

- **`pass_on_dividends` and decision 36.** The payout takes its share of what is left of the net royalties *after* the tax, and the repaired
  `pass_on_dividends` splits it as it splits a dividend: what went to outside holders is not paid twice. The gross sum is nowhere the base. The
  player's company pays the tax and passes nothing on by itself.
- **What a group can spare.** A royalty is paid by the workshop from its own cash left after wages, never by the group and never on credit. The tax is
  capped by `Account::Group(g).spendable`, as in Task 13.
- **Entry of a guild, plots, licences.** `may_use` only takes methods away (a kept right) or puts a price on them. Every other question is asked as
  before.

## Decisions

1. R11, royalties: only those who would pay are counted. The holder's own workshops and the other free givers are left out.
2. R11, "made for the same market": the capacity of every open workshop that sells the good at that market, by the node's method where its type has one.
3. "No market price yet" (decision 32) means: the good is not in trade, or no market is in reach. Then its usual price counts.
4. The upkeep of a research house counts as paid for research beside the pay of its scholars, so it lowers the tax.
5. A kept right never stops a mine of the state: that holds for the state itself and its enterprises, and for mines alone. They pay like the others.
6. The player may sell at any time, never back. A state's right makes no news.
7. A node filled by the gift alone has no giver, so it has no right and is free at once.
8. A negative length of a list in the saved section is refused; `eras_shut` had shown that the first version of the new readers took it.

## Checks

| Check | Result |
|---|---|
| Own tests `research_rights` (20), `agents::research` (6) and the neighbours (research, production, eras, methods, tax, fiscal, news, stats, save, founding, investment, shares, bankruptcy, succession, player commands, local rule, events, dividends) | 1451 run, 1450 passed, 1 failed (below) |
| `cargo fmt --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| "Nothing changes": 26 weeks, eras (1, 1), parent against this commit, flat and free data, seed 42 with 1 worker and seed 7 with 8 | every section of the save has equal bytes, except `agents.research` (new layout) |

**The one failure is not of this task:** `stats::write_guard_tests::cash_fields_have_no_direct_runtime_writes` points at
`agents/regional_guilds/names/carrying.rs:73`, guild package G as merged into this branch. The repair stands in `82b45551` on
`claude/guild-g-moved` (now `e1700663`), which I have not merged, since the order says to wait for word of it.

The tests of the rights were written together with the code, not strictly before it. So nine rules were broken on purpose in one run (exactly a tenth is
enough, the larger number wins a tie, a kept right stops nobody, a double gift, the state keeps what it inherits, an owner always sells, the tax reads
the wrong year, the royalty is left out of the worth, a coin too much a week): 15 of the 26 tests failed, then the code was put back.

The two examples of R11, set up in the engine at usual prices with the placeholders: twelve bakeries in six towns 65,604 against 29,280 a week, so the
owner sells; three of five 11,928 against 68,320, so it keeps. The spec's own numbers are tested as plain numbers.

## For later

- The sample nation has four cities, so two villages stand in as towns in the test of twelve.
- A group that moves to another currency area, and a right used from abroad: Task 17.
- `views/eras.rs:54` was not touched (order): it still shows `royalty_permille: 0` and `Terms::PLAIN`. **Whoever works on the views must join it.**
- The client: `SellRight`, `Shut::Kept` as a reason, the events `PatentKept` and `RightSold` with their two article kinds, the new cash row.
