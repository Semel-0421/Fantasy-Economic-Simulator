# Systems that change decisions on repeated trades

December 5, 2026 · Design discussion draft · [Korean version](TRADE_SYSTEM_DESIGN_2026-12-05.ko.md)

## Several uses for the same cargo

The first experiment compares selling now, fulfilling a delivery, and pursuing a distant market with the same cargo. A cash-strapped merchant, a merchant seeking a reliable buyer, and a merchant willing to risk a higher margin should have reason to make different choices. The simulation already provides stock and buyer liquidity, cargo capacity, transport cost and risk, and delivery requests with deadlines and bonds. The first mockup tests whether those values can become alternatives at one port. [Market design](../systems/SYS_MARKETS.md) · [Requests and delegation](../systems/SYS_AUTOMATION.md) · [Route hazards](../systems/SYS_ROUTE_HAZARDS.md)

| Candidate | Recurring decision | Existing systems |
| --- | --- | --- |
| **Choose a buyer for the cargo** | Sell for cash and space, commit units to a delivery, or take them to a distant buyer. | Market purchasing capacity, observation age, costs and arrival date, request bond and deadline |
| **Invest to change future trade costs** | Tie up profit in more stock or invest in storage, production, or carrying capacity. | Facilities, warehouses, logistics, credit and collateral, accounting |
| **Delegate a route and intervene when conditions change** | Set a minimum margin, purchase ceiling, and inventory floor. Respond to exceptions by rerouting, holding, or investigating. | Delegation, market liquidity, delays, and route records |

The buyer choice is the first proposal. It fits the existing market, cart, and gate and makes it possible to evaluate whether exploring the guild or the location provides information that changes a trade. Investment and delegation are subsequent decisions for established merchants.

## Example · Twelve sacks of flour

Each sack cost 6 coins. The examples calculate profit on the units sold at that step. Unsold cargo remains in the ledger. Taxes, encounters, and refundable bonds are outside this illustration.

- **Sell at the current market.** Selling twelve sacks at 7 each earns 12 coins of profit and frees the cart.
- **Deliver eight sacks to the baker.** At 9 coins per sack and a route cost of 6, the delivery earns 18 coins and leaves four sacks. Read the deadline and bond at the guild and check arrival at the gate.
- **Pursue the port quote.** The last observed price was 13 coins and the trip costs 8. Selling six at that price earns 34 coins. If a buyer takes only two, the realized profit is 6 coins with ten sacks left. Show the age and observed quantity alongside the old quote.

The guild board describes actual requests. The warehouse and gate provide storage and transport choices. Observations carry a week and a source. A shortage can resolve and be revisited in the ledger. Link causal explanations to recorded events where possible and present unsupported price movements as observations.

## Mockup acceptance

Repeat the same place and good under ordinary conditions, rising demand, and recovered supply. Before settling, players should be able to explain why they selected their option. After arrival, they should be able to identify any change from the original estimate. Ordinary sales should stay direct. Changed conditions should give players a reason to inspect local evidence. Use fixed scenario states or saved snapshots to verify reproducible prices, availability, and settlement first. [Previous trade research](TRADE_GAME_APPEAL_2026-12-04.md) · [Location exploration](../06_Design_Additions.md)
