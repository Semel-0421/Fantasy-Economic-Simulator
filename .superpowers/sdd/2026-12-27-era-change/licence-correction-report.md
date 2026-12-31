# Correction after Task 3: goods nobody knows and the licences

Commit `e7c83edc`, parent `06621bd9` (the report of Task 3). Asked for in the review of Task 2: in a world (1, 4) the
yearly review could put a good under licence that no nation knows, and counted such goods in the merchants' votes.

## What changed

- `agents::eras::is_known` answers for all: in trade, or its node finished somewhere. `views::goods` (`GoodView.known`)
  asks it alone; the doors asked it before and get the same answer, since they look only at goods not in trade.
- `agents/policy_system.rs`: the review holds one list of the known goods. `change_licensed_goods` goes over those only,
  for adding a licence and for lifting one, and so does the loop of `count_goods` over the goods under licence.
  `Review::new` and `Votes::new` are taken out of the code that was there, so that a test can reach the count.
- `commands/support.rs` `known_good` asks `is_known` too. It serves `BuyGoods`, `SellGoods`, `ConsignGoods`,
  `WithdrawConsignment`, `MoveCargo`, `MoveGuildHallCargo`, `BuyLicense` and the trade board view. `Lobby` refuses
  with "Unknown good." after its own check.

A good that is known but not in trade yet can be put under licence and be lobbied for, as asked.

## Tests, each seen to fail first

| Test | Before the change |
|---|---|
| `policy_system::era_tests::state_enterprises_license_no_good_nobody_knows` | both nations licensed base good 10, unknown |
| `policy_system::era_tests::merchants_vote_on_the_price_of_licences_they_know` | -250 votes in place of 500 |
| `eras_shut::the_player_cannot_trade_license_or_lobby_for_a_good_nobody_knows` | licence and lobbying were accepted |

The first runs the review itself in a world (1, 4) in which only state enterprises speak and every good of era 1 needs a
licence already. After one nation has finished the node of glass, both nations license a good of that node. The order to
buy was added to the third test after the change.

## Checks

| Check | Result |
|---|---|
| Package gate `cargo nextest run --workspace --all-features` | 3605 run, 3605 passed (2 slow), 97 skipped, 686 s |
| `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| Nothing changes at (1, 1) | `sample`, 56 weeks, seed 42, 1 worker, so the review of week 53 is inside: 78 of 78 sections equal, 4,220,891 bytes, `stats.history` included; none new, none left out |

The comparison is between `06621bd9` and this commit, with the helper of the Task 2 report. It took a second a side.

## Other choices made once a year or by chance

Looked at: every place in `fes-sim/src` that reads the list of goods or its length (`goods`, `good_count`,
`base_good_count`), and the files that act at the new year. Files that draw at random were gone through for goods only
where they name one. Nothing else picks among all goods. The loops over types are in the report of Task 2.

| Place | Why it is safe |
|---|---|
| `subsidies.rs`: necessities, dearest necessity, least aided | only those with an aid line that ran last week |
| `defense.rs`: the army's purchase | a share of the units that lie on the shelf |
| `start/`: demand and balances | demand is covered by Task 2, balances read crops that stand |
| merchants' bids, hired carriage, agency offers | read what is asked for, stocked or carried |
| `metal_purchases.rs`: pieces and metals | coin metals and pieces of them |
| `treasure.rs`: items | goods with the tag `treasure`; the data hold none of a later era |
| `seasons/calendar.rs`, forecasts | the goods of `harvest.csv`: grain and produce |
| `contract_system.rs` `may_carry` | reads the licence of a good that is carried |
| `economy/world_events.rs` | hits a category; cells at rest take no price step |
| `world/extras.rs` specialties, `travel.rs` surcharge | `aether_vein` names `aether_stone` (era 3), but its category holds no good of an earlier era |
| `scenario/mod.rs` | a written scenario names the good |
| `policy.rs` start list | the licences of the data stay on unknown goods and hold from the day the good is known |
