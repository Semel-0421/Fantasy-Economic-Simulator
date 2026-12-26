# Order U: a share sale the group cannot pay goes on to the households

Branch `claude/eager-planck-4wbhpn`, on top of `28d3c144`. Model: Opus, no subagents. The rule is the user's decision of 2026-12-27, as given in the lead's order; DEC-129 has a dated amendment.

**Result.** `SellShare` sells to the group as many whole shares as its cash pays for, then to the households of the facility's nation, at the same price. The rest stays the player's. In Chapter 2 the sale on the rumour is accepted: 13 of the 20 shares sell. The five-year runs do not change.

## What changed

- `agents/asset_prices.rs`: `ShareBuyers` finds who buys how many. The player's sale, its check, the bank's forced sale and the private banks' own sale all use it. They return a `ShareSale` (price, shares to the group, shares to the households) in place of a sum of coins.
- `agents/bond_desk.rs`: `HouseholdBid` is the households' part, split into asking and paying. The arithmetic and the order of the payments are as before.
- `commands/securities.rs`: `SellShare` asks a copy of the week's offers in `validate` and sells through `sell_shares_for_player` (which had no caller) in `apply`.
- `02_Data_Formats.md`: the new event.

## The lead's points

Nothing in the code speaks against them.

- **Partial sale:** the command is accepted if one share sells. Preview and sale share one function, so they name the same numbers.
- **No standing order:** a margin call does sell "week after week" (DEC-130), but there is no carried remainder behind it. The bank looks at the debt again each week and starts a new sale. A plain sale would need new saved state, so nothing was built.
- **Offers:** the households pay out of this week's offers, which the sale uses up. A bad newspaper report on the group lowers what they are willing to pay, as in a forced sale.
- **Rich group:** the same transfer, share entry and income entry as before. The households are not asked.
- **Far sale** (unified exchange): the coins of both buyers go on to the player's account in the share's nation, as before.

## Chapter 2 at turn 33

`the_shares_can_be_sold_on_the_rumour` now plays eight weeks and passes (734 s, release build). It checks that the sale is accepted, that the week's event equals the preview and that both objectives are reached. It stays ignored, in the long profile.

| Offered | To the group | To the households | Left | Price | Coins |
|---|---|---|---|---|---|
| 20 | 3 | 10 | 7 | 22,036 | 286,468 |

The number is the one measured for order S. The price was 22,035 there, on an older base.

**Text.** No line of `s2_shares_and_bonds.ron` promised that all 20 shares sell at once, but two did not tell the whole rule. They were first proposed here and then changed on the lead's order; see "The two lines of Chapter 2".

| Line | Before | Now |
|---|---|---|
| 12, intro | "… but the workshop's small group buys back only a few shares a week." | "… but the workshop's small group can buy back only a few shares. Local households may buy more, as far as their savings go." |
| 33, rumour | "Sell your shares this week at the current price, or risk holding them." | "Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk." |

The translations in `web/src/i18n/scenario/` use these English texts as keys, so they change with them.

## `long-tests.md`, scenario 2 (by reading, not run)

- **Golden path:** its stop, the refused sale in week 7, is gone. The later checks should hold. It asks for a bond purchase of at least 1,000,000; the player has about 1,050,000 by then (744,280 left after buying, 20,000 dividend, 286,468 from 13 shares). It asks for a profit of 130,000; with only 3 shares sold it was 161,417. Not proven until the test runs.
- **`restored_scenario_plays_the_same_s2`:** stopped at the same refusal, so that cause is gone too. Whether the restored game then matches is not known.

## For the client

| Kind | Name | Change |
|---|---|---|
| Command | `SellShare { facility, count }` | same fields; accepted when at least one share sells |
| Refusal | code `NoBidder` (`no_bidder`), "Nobody can pay for a share this week." | replaces `Other`, "The group cannot pay for them." |
| Event | `SharesSold { facility, requested, to_group, to_households, price, coins, continent, turn }` | new, for each sale, also a full one; `coins` are in the coin of `continent` |
| Preview | `CommandPreview.share_sales: Vec<SharesSold>` | new; left out of the JSON when empty, so other previews read as before |

- What stays with the player is `requested - to_group - to_households`.
- Preview: `coins` is the sum over all shares that will sell.
- `web/` was not touched. Its event schema (`web/src/sim/types.ts`) does not know `SharesSold`, nor does its preview schema know `share_sales`. Both are checked in its tests only, not while it runs. `write_web_fixtures` and its count of events are unchanged, as with `PurchaseCancelled`.

## Five years, small set, seed 1

Flat and living start, 260 weeks, old code (`28d3c144`) against new: the world's hash and all events are the same in every week. No week differs, 0 differences.

## The two lines of Chapter 2 (for the client's text tables)

Line 12, `intro`, old:

```text
Start at the bank in k0n0r0c0 with 10,000 coins. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group buys back only a few shares a week. Your final wealth includes coins, deposits, shares at market price and bonds at face value.
```

New:

```text
Start at the bank in k0n0r0c0 with 10,000 gold. Buy company shares or national bonds. Share prices reflect buildings, cash and two years of earnings, divided among 100 shares. You may hold up to 49 shares per company, but the workshop's small group can buy back only a few shares. Local households may buy more, as far as their savings go. Your final wealth includes coins, deposits, shares at market price and bonds at face value.
```

Line 33, `rumour`, old:

```text
The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell your shares this week at the current price, or risk holding them.
```

New:

```text
The workshop may have lost a ship carrying its tools. If true, it could lose most of its cash. Sell what you can this week at the current price: the group and local households may not have the coins for every share. What you keep is at risk.
```

- This branch does not hold the money texts (`acb57e30`), so its other lines still say "coins". The intro already says "10,000 gold", as on `rust-port`. At the join, line 12 conflicts: take the new line above. Line 33 names no amount and is unchanged on `rust-port`.
- No engine test reads either line.
- `web/tests/scenario-i18n.test.ts` wants every scenario line in all languages. It fails on these two lines until the tables are changed, as it already must on `rust-port` for the lines of `acb57e30`. `web/` was not touched and the test was not run.

## Checks

- Five new tests in `tests/player_commands_b.rs`, all seen failing first: poor group, rich group, group without coins, nobody can pay, and the sale through the week's Commands phase. Each sale also checks the share counts, the coins of all sides and that a preview changes nothing.
- `cargo fmt --check` and clippy (`--workspace --all-targets --all-features -D warnings`): clean.
- 352 tests of the touched modules and their neighbours (player commands, stock market, securities, seizure, investing, preview, serde): passed. One of them, `stock_burst_stops_credit_in_every_nation_of_the_continent`, hit my time limit of 590 s in the test build and passed in the release build (247 s); six more that the limit cut off passed there too.
- Not run: the full default suite, the golden path and the save test of scenario 2.
