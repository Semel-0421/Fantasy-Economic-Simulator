# V44 Plan B: known quotes and weekly travel — design

[한국어](2026-12-19-v44-plan-b-design.ko.md) · 2026-12-19 · design approved by the user in conversation (12-19)

## Why

The native 4-1 client lets the player pick a trade trip. They need the last prices they saw in other towns, with their age. On a plain move they may also wait a week on the road. Setting off is a commitment: the risk of the trip is a game element (D12). This covers builds 8 and 9 of the [V44 consultation](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/fcc66cb653923755c4f3a7c51232971923cb8b23/Docs/superpowers/research/2026-12-18-v44-backend/review-plan.md).

## Decided by the user

| | Decision |
|---|---|
| D12 (12-18) | No turning back. Each week on the road is move or wait, nothing else. |
| 12-19 | A trip with goods to sell never waits. Only a plain move, with an empty cart, may wait. |
| DEC-151 (12-19) | The toll is paid at departure, as a travel pass bought in advance. It is never refunded. This replaces the consultation's plan to hold the toll and pay it on entry (review-plan §8, §9-3). |
| 12-14 | Other towns show only the last seen quote and its age. |

## Known quotes

- The engine remembers, per market, the price of every good it trades and the week seen. Only the latest observation is kept.
- It records at the opening of a week, when the player has arrived in the game and stands at a market. Prices change later in the week, so a player who leaves that week does not learn the new ones.
- The view also gives the market where the player stands now, with today's prices and an age of 0. On the road there is no such market.
- A market never seen is absent from the view; the client shows "not seen". A place without a market records nothing.
- The view holds node, currency, week seen, age in weeks, and good/price pairs. No stock, demand or bids.
- Saved as a new section, `agents.known_quotes`. A save without it is refused, as with every missing section today.
- Recording is the same in free mode and scenarios. It changes no rule.

## Waiting on the road

- A new queued command, `WaitOnRoad`. It moves the arrival one week later. Without it the week is a move, as today.
- Only with an empty cart. With any goods in the cart the trip is a trade trip and goes to the end. The cart is read when the week runs, so a player robbed of everything may wait.
- One per week. Not in the week of departure: that week's move is the departure itself.
- No fee, no second encounter roll (DEC-017, DEC-026), no refund.
- Free mode only. Scenarios refuse it.
- Trip timing does not change: a one-week road left in week 10 is on the road in week 11 and trades at the destination from week 12. Every plain move therefore has at least one choice.
- The client reads `travel_destination` and `arrival_turn` from `views::purse`; moves left = `arrival_turn` − this week + 1.

## Approaches

| | Trade-off |
|---|---|
| **Chosen:** waiting moves `arrival_turn`; the toll stays paid at departure | Smallest change, no new travel state in the save |
| A journey record with progress, held toll and payment on entry | Closer to DEC-014's wording, but held money must be saved and counted in every money total, for the same amount paid |

For quotes, keeping up to eight observations per town (pixel UI draft, 4.6) was left out: the user's decision is the last quote only.

## Not in this plan

Price history, interruptions on the road, news while travelling, any benefit for waiting, client screens, and Plan C (securities, wire format).

## Known limits

- Waiting gains the player almost nothing under today's rules: nothing new is learned on the road.
- The pass is priced at the destination's current prices, so its price hints at them. This is how `trip_quote` already works.
- The new section changes every world hash, so the golden files are re-recorded once.
