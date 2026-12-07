# Proposal: interest groups refined from real economic actors (2026-12-08)

Korean: `ECONOMIC_ACTORS_2026-12-08.ko.md`. This is a proposal, not a decision. It relates to:
- DEC-055: interest groups
- DEC-141: intermediaries
- DEC-142: the statistics office

## 1. Real economic actors

| Group | Actors |
|---|---|
| Households (S.14) | households, sole traders |
| Non-financial corporations (S.11) | producers |
| Financial corporations (S.12) | central bank (S.121), deposit-takers (S.122), funds (S.123-124), other financial intermediaries such as bill discounting (S.125), financial auxiliaries such as brokers, exchanges and money changers (S.126), money lenders (S.127), insurers (S.128), pension funds (S.129) |
| General government (S.13) | central, local, social security |
| Non-profits (S.15) | churches, charities, associations |
| Rest of the world (S.2) | other economies |
| Historical commerce | merchant guilds, craft guilds, chartered trading companies, factors (agents of one firm), commission merchants (fee, no ownership of goods), carriers and shippers, wholesalers (own market stock), merchant banks (bills, exchange, trade finance) |

## 2. Already in the game

- households
- facilities with companies and private enterprises
- state enterprises and the national reserve, acting as bank and monopolist
- state, nobles and towns
- guilds, which mix merchant and craft roles and run insurance
- merchant groups, acting as factor and carrier
- exchanges and ventures
- cross-continent trade

**The market trader float has no real counterpart.** It is a nameless shared pot standing in for a wholesaler.

## 3. Recommended for the game

1. **Wholesaler (market trader).** A group per node that owns the market stock and cash. It replaces the float. A sale then fails openly ("the wholesaler cannot pay, so it does not buy"). The cut today is silent: goods pass and money does not. Statistics also gain a counterparty.
2. **Trading company (B, principal).** Approved: buys, carries and resells.
3. **Carrier (B, carries for a fee).** Approved. Recommended as the same kind as the trading company, with two modes of business.
4. **Split guilds into merchant guilds and craft guilds.**
   - Craft guilds: quality, licences and entry in producing trades.
   - Merchant guilds: insurance, hall warehouses and trade interest.
   - The split matches the statistics office's industry classification.
5. **Rest-of-world sector**, for statistics only. Cross-continent trade then has its own sector, so the SFC keeps a zero residual.

**Later:**
- merchant bank: the bill channel is small, about 4M a year
- commission broker: it overlaps with the carrier's fee mode
- a separate insurer: guilds handle insurance well today

**Not added:**
- pensions, funds and social security: they do not fit the setting
- churches and charities: small economic effect
- a separate central bank: the national reserve already plays that role

## 4. Decisions needed

1. A wholesaler replaces the float (recommended).
2. Trading company and carrier as one kind with two modes (recommended).
3. Split merchant and craft guilds (recommended).
4. The rest of the world as a statistics-only sector (recommended).

## Sources

- [UN SNA 2008 ch. 4](https://unstats.un.org/unsd/statcom/doc08/sna-chapter4.pdf)
- [EUR-Lex ESA 2010](https://eur-lex.europa.eu/eli/reg/2013/549/2025-09-01/eng)
- [ABS institutional sectors](https://www.abs.gov.au/statistics/detailed-methodology-information/concepts-sources-methods/australian-system-national-accounts-concepts-sources-and-methods/2020-21/chapter-4-institutional-units-and-sectors/institutional-sectors)
- [EH.net medieval guilds](https://eh.net/encyclopedia/medieval-guilds/)
- [Britannica merchant guild](https://www.britannica.com/topic/merchant-guild)
- [World History medieval guilds](https://www.worldhistory.org/Medieval_Guilds/)
- [LSE commission trading](https://blogs.lse.ac.uk/businessreview/2016/09/01/commission-trading-allowed-italian-merchant-banks-to-flourish-in-the-16th-century/)
- [EGO trading companies](https://ego-ploneui.uni-trier.de/resolveuid/e489c2fe353d4c8aac71810a9ce34249)
- [Factor (agent)](https://en.wikipedia.com/wiki/Chief_factor)

## 5. First direction: the wholesaler owns stock and cash (superseded by section 6)

- A wholesaler per node owns the market stock and cash.
- It buys only what its cash covers and takes the rest on consignment.

The user rejected this direction on 2026-12-08: it gives the wholesaler too much power.

## 6. Decided direction: cash stays with the traders; the wholesaler only runs the market (user, 2026-12-08)

**Who holds what**
- Sellers keep their goods at the market on consignment. Sellers are producers, merchants, trading companies and household surplus.
- Buyers pay sellers directly. There is no shared pot.

**What the wholesaler does.** It is a market operator, like an exchange, a market keeper or a broker.
- It matches offers and bids. Price setting is today's supply and demand step.
- It stores consigned stock. Decay follows the stock-decay rule.
- It takes a fee, much smaller than today's 25% spread.
- It is owned by a merchant guild or the town.
- A tiny stabilising stock bought with its own cash is still under review.

**What improves**
- No float-shortage cut. Unsold goods simply stay with the seller.
- Every payment has a payer and a payee. This fits the statistics office (DEC-142) and a zero-residual SFC.
- Merchants profit from the price difference, not from a pot.

**Problems and answers**
- *Sellers wait for their money.* They can discount bills secured on consigned stock, with the bank or the merchant guild.
- *Some sellers want to sell now.* They can sell at once to standing bids.
- *Order of sale.* First in, first out; household surplus first, as in DEC-117.
- *Money held in the float at the start.* It goes to sellers as their starting cash.
- *Money that reaches the float today, such as state defence.* It is redirected to its real recipient.

**Left to the spec**
- the fee and storage rates
- who owns the wholesaler
- whether there is a stabilising stock, and its cap
- the rules for bills secured on consigned stock
- the new counterparty for every path that uses the float today
