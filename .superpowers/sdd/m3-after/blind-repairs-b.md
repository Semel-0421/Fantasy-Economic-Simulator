# Repeated work of the blind review, part B (order W2)

Pushed on `claude/relaxed-rubin-2zlkts`: this session may push to no other branch, so `claude/blind-repairs-b` does not exist. The commits of W2 are the ones in the table, in the order C4, B10, B3, C6, B9, C8, B7, B1, B13, B4, C3. Two of them stand before the W4 repair in the history. The merge of `origin/rust-port` `7bca84bb` after them had no conflict and no change of its own.

**Results are unchanged.** No golden records were made.

**Done.** Entries visited in one year from the living start, seed 1 (`data/free` / `data/fullscale`); an index that replaces a walk is counted in "after". The first counts of C4 and B3 were taken before W4 joined; the numbers here are the ones on the W4 code and differ from those in their messages.

| item | commit | before | after |
|---|---|---|---|
| C4 debts, contracts and carriages per asset reader | `b35edde5` | 196,943 / 631 M | 29,000 / 89.6 M |
| B1 rows at a source | `45f67343` | 25,600 / 9.93 M | 4,844 / 117,204 |
| B1 company rows per calendar contract | `45f67343` | 156,672 / 61.3 M | 0 / 0 (in the row record, below) |
| B1 contracts per candidate row | `45f67343` | 50,108 / 12.6 M | 2,860 / 283,248 |
| B3 merchant rows per utilisation | `c2aa568d` | 142,464 / 99.3 M | 24,685 / 3.2 M |
| B9 carriages of a row | `c47a330b` | 107,429 / 61.7 M | 1,785 / 34,236 |
| B7 carriages at pay day | `2df4d567` | 41,958 / 20.1 M | 756 / 14,072 |
| C6 rows, markets, pairs per agency quote | `60fc2bd6` | 0 / 48.3 M | 0 / 68,000 |
| C8 share rows per dividend | `1dcfb463` | 65,707 / 42.9 M | 4,706 / 229,614 |
| B13 estates per receipt | `2be49758` | 3,148 / 9.0 M | 339 / 20,091 |
| B4 contracts projected into calendars | `b8c2bb14` | 1,260 / 21,501 | 1,232 / 13,875 |
| B4 row record | `b8c2bb14` | 37,632 / 1.80 M (1,152 / 557,500 before B1) | 36,608 / 1.25 M |
| C3 members per top-up plan | `8492b321` | 3,120 / 40,676 | 1,560 / 20,338 |
| B10 assignment × lot, opening build only | `81aecb35` | 534,471 / 887 M | 32,464 / 1.05 M |
| B10 markets, opening build only | `81aecb35` | 19,008 / 69.3 M | 8,521 / 4.25 M |

**Time.** A year of the large set took 3 min 56 s before (one run) and 3 min 34 s to 4 min 6 s in the runs after each item. The visits were cheap ones: no gain in run time can be shown.

**How it was shown that results are equal.**
- Each commit: old code (`36367103` with the W4 repair) against new, `data/free` and the flat start (`Default_Seed1_ThirtyYears`), seed 1, five years. Compared were the event stream and the world hash of all 260 weeks and the hash of every saved section at the five year ends (1,520 and 1,500 sections).
- Large set, 52 weeks, the same comparison: every item, B9 together with C8. B7 ran before a last rearrangement of the same lines; the later runs contain its final form.
- After the merge: `origin/rust-port` `7bca84bb` against the merged tree, `data/free` and flat start, five years, the same comparison: equal.
- In builds with the feature `testing` B1, B3, B4, B9, C3 and C8 compare each shortened answer with the full search.

**Limits kept.**
- B4: a signing books the tied merchant row and adds one contract; only these are brought up to date, and all dates are projected again when a company loses the row. The pair plans are still dropped after each signing (592 / 49,214 in 8 / 124 signings): a plan reads the parties' coins, their rank at the market and the calendar, which a signing changes.
- C3: a mark changes the plan only for a row that would get coins, so the plan is made again only then. In the counted year that never happened.
- B13: the row of each estate's group is kept beside the estates and made again on load; it is not saved.
- C8 and W4 both touch `agents/production/upkeep.rs`, in separate functions: W4 the buffer in `Upkeep::run`, C8 `snapshot_dividends` and `pay_holders`.

**Left out**, with the visits of the same year (small / large):

| item | visits | why |
|---|---|---|
| B1 `company_returns` per priced lane | 2,879 / 296,260 | a load sent in the same pass adds a return, so the week's calendar is out of date |
| B5 position per contract; returns per ended contract | 900 / 132,174; 0 / 15 builds | comparing two integers; rows move when a contract ends, so an index costs more code |
| B2 commitments of all rows | 5 / 468 | nothing to win |
| B13 `liquidation.rs` 86 | none | a merchant's lots already come from the owner's index |
| C7 freight of the quarter | 319 / 4,656 | needs access by range in `stats/journal.rs`, a file outside the order |
| C9 output unit by unit | 109 / 816 tries in 105 / 781 calls | almost always one try |
| C12 alternatives per bid | 0 / 0 | there were none in the year |
| B6, B8, B14, C10, C11 | 0 / 0 | not reached in the year |

One year from one start is a small sample: an item that shows 0 here can still cost in another world.

**Files outside the list.** None. `agents/merchants/exits.rs` got the new type of the estates.

**Checks on the merged tree.** fmt and clippy (`-D warnings`, all targets and features) clean; full default suite: 3262 tests passed, none failed, 71 ignored by default.
