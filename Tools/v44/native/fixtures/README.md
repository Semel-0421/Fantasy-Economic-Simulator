# S0 mock fixtures

Mock shell replies for building screens before the shell is ported (plan `2026-12-20-v44-client-migration.md`, section 6). Shapes are defined in `../contract.md`. Every file is a whole reply envelope (`{id, session, version, ok, value}`) unless noted.

## One story

Free mode, week 27, player at node 4 (`aur_n1_r1_c1_v1`, currency 0), good 5 (`produce_mid`, price 6).

1. `receipt-closed-sell.json`: in week 26 the player sold 2 units (receipt 16, closed).
2. `buy.json`: in week 27 the player buys 10 units (receipt 17, open). Cash 500 → 440, holding 3 → 13.
3. `tradeBoard.json`: the board after that buy: receipt 17 cancellable for 60; the 3 older units can sell.
4. `receipt-open-buy.json`: receipt 17.
5. `cancelPurchase.json`: receipt 17 cancelled whole. Cash back to 500, stock back to 50.
6. `tripQuote.json`: `previewTravel` from node 4 to node 3, with guards.
7. `knownQuotes.json`: node 4 live, node 3 seen 3 weeks ago.
8. `settlement.json`: node 4.

These are separate states, not part of the story:

- `tradeBoard-limited.json`: the cart is full of this week's purchase: `buyLimit` and `sellLimit` set.
- `buy-replayed.json`: the same request sent again after the events expired.
- `wait.json`: week 32, an empty cart on the road; the wait was used (`waitLimit: week_spent`).
- `settlement-city.json`: node 3, player without a company: national bank refuses with `needs_company`.
- `purse.json`: a player with a company, a national loan (lender 0) and a private-bank loan (lender −3 = group 2).
- `refusals.json`: not an envelope. `envelope` is one refused reply; `errors` holds one `error` object per code (26 engine codes + `old_save`).

In `buy.json`, `buy-replayed.json`, `cancelPurchase.json` and `wait.json`, `view` is cut down to the keys that changed. A real view carries every key `trade::Game::view` writes. Ids, prices and fees are illustrative, not from a run.

## Which screen task uses which file

| Task | Files |
|---|---|
| S1 market, immediate trade | `tradeBoard.json`, `tradeBoard-limited.json`, `buy.json`, `buy-replayed.json` |
| S2 receipts and cancel | `receipt-open-buy.json`, `receipt-closed-sell.json`, `cancelPurchase.json`, `tradeBoard.json` (`cancellable`), `refusals.json` (`cancel_instead`, `receipt_*`) |
| S3 refusal texts | `refusals.json` |
| S4 route book and road | `tripQuote.json`, `wait.json`, `refusals.json` (`not_travelling`, `carrying_goods`, `week_spent`) |
| S5 known quotes | `knownQuotes.json` |
| S6 town panel | `settlement.json`, `settlement-city.json` |
| S7 finance counter on lenders | `purse.json`, `settlement-city.json`, `refusals.json` (`needs_company`) |
| S8 save messages | `refusals.json` (`old_save`) |

Check: `node -e "JSON.parse(require('fs').readFileSync(process.argv[1],'utf8'))" <file>` passes for every file.
