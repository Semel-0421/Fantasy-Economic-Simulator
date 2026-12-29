# Task R11: Rulers answer (DC6)

## Please look at these first

1. **Whose tax the vote reads: a reading of the plan to confirm.** Q-o says "the purse of this house". For a toll that is the house of the territory. The facts of a vote and the memory of the last vote (`vote_dir`) stand once for each nation, not for each house. So all extractors of a nation read its gates and the tax of the **king's** house, and still vote as one. A vote by each noble's own tax would need a memory for each house and would let extractors of one nation vote against each other. If you want that, it is one column by node in place of the one by nation.
2. **The review adds the tax of its own week.** The yearly tax is paid in the first week of the new year, before the review; the books close at the end of that week (P-n). By the books alone every extractor would compare a year without its yearly tax with one that has it, and would turn every year. `local_rule::tax_years` therefore adds this week's tax from the journal. The books themselves close as the income does.
3. **An older test has been red since R10 and my R10 report did not name it:** `lord_relief::trading_companies_pay_as_before`. My R10 run took only a part of that file. No rule is at fault: relief lowers the figure (DC1), and since R10 the figure cuts the company tax, so from the second quarter the two worlds of the test pay differently. The test now sets the figures to 0.

## Each condition changed, and what it was

| Who | Condition | Before | Now |
|---|---|---|---|
| Improver, relief | gives a step | supply under 900, and his keep is covered | (supply under 900 **or figure of the place over 300**), and his keep is covered |
| Improver, toll | keep not covered | raises | raises, **unless the mean of the territory's cities is over 300: then he holds** |
| Improver, toll | keep covered | lowers | the same, also when they are restless |
| Improver, vote on tolls | treasury under its target | for higher | for higher, **unless the mean of the nation's cities is over 300: then for neither** |
| Improver, vote on licences | treasury under its target | for more | the same: DC6 speaks of tolls alone |
| Extractor, toll | goes on, stands or turns | toll of the territory, this year against last | that toll **plus the tax of its house** |
| Extractor, vote | goes on or turns | tolls and licences of the nation | those **plus the tax of the king's house** |
| Matcher | all | | the same |

The purse still limits relief: DC6 waives it for the toll only. The improver's vote is one rule for kings and nobles, so an improver noble holds as well.

## Built

- `discontent::restless`: the lands whose cities are over the figure on their plain mean; one function for territories and nations. Every city counts once. Villages do not count, also free ones: the plan names only R9 and R10 for them. A land without a city is not restless.
- `TollFacts.restless`, `VoteFacts.restless`, `ReliefFacts.figure`; `VoteFacts.gate_income` is now `income`. `relief_move` takes the regional rules too.
- `LocalRule`: `tax_year`, `tax_last` by node. Section version 2; version 1 is refused, as Q-c says. Both start at 0, like the tolls, so an extractor goes on after the first year.
- Key `discontent.answer_permille`, 300, in both `config.csv`.

## Tests

New, `tests/rulers_answer.rs` (9): the seven of the plan, `the_review_reads_two_whole_years_of_tax`, `a_save_with_a_tax_there_cannot_be_is_refused`. Without the rule it names, each of the three tests of the improver fails. Without the tax in the sums, the three tests of the extractors fail; without the week of the review, the one of the two years.

| Older test | Change |
|---|---|
| `lord_toll::each_ruler_moves_by_his_facts`, `lord_relief::each_ruler_moves_by_need`, `royal_vote::each_king_votes_by_his_facts` | new fields and argument |
| `lord_toll::a_save_with_tolls_there_cannot_be_is_refused` | section version 2 |
| `lord_relief::trading_companies_pay_as_before` | point 3 |

## Checks

- `rulers_answer`, `lord_toll`, `lord_relief`, `royal_vote` and the unit tests of `local_rule`: 73 run, 73 passed.
- fes-data `dispositions`: 4 run, 4 passed.
- `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: the whole suite, `web_fixtures`, the client. The client reads none of the changed names.

## Older tests that may turn red

Those that play over a new year and lean on tolls, relief or votes: `economy_health`, `policy_commands`, `systems_finance_*`, `houses_consume`; those that pin the version of `agents.local_rule` or the list of keys: `web_fixtures`, `serde_roundtrip`.

## For R12

`restless` reads cities by their level. A village that becomes free stays out of the mean.
