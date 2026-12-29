# Task 12: Merchant guilds compete for insurance (U1-U3, MG3)

`agents.trade_books` stays version 1 with four more columns, so a save made before this commit does not load.

## To decide: two cartels can hold each other down for good

Read as written, "a cartel goes to the lowest step of a neighbour under the standard" counts every neighbour under it, another cartel too. Two neighbouring cartels that once followed an undercutter then each see the other under the standard and stay there after the undercutter has gone back to it; it spreads from region to region. Built as written. **Proposal: only the step of an undercutter counts.** One line in `TradeBooks::moved_steps`.

## Built

- **`agents/trip_insurance.rs`** (new): `trip_insurer`, `GuildOffers` (what each guild asks; the merchants keep it for the week, worked out before they act), `Membership`, `player_cover`.
- **`agents/trade_books.rs`:** `premium_move`, the year's premiums and claims, `claims_last` (the reserve a guild needs to insure). All moves are worked out from last year's steps before one is written. A load refuses negative steps and coins and more rows than groups.
- **Merchants** (`job_trip.rs`): the insurer that took the premium is carried to the encounter and owes the claim.
- **Player** (`travel.rs`, `journey.rs`): the same for a single road and a journey. `TripQuote`, `PlannedWay` and `TripQuoteView` name the `insurer`. `TripOptions.guild_member`, `member_here` and `insurance_guild` are gone.
- Client: only what it needs to compile; it does not show the insurer yet.

## When a claim falls due

- **The guild became poor:** it pays what it has. The rest is a debt of kind `Claim` in the guild's coin with the statutory interest that already held, paid from later cash. Nobody steps in; before, the households paid for a guild towards the player.
- **The guild was closed:** no code closes a guild today. A row that is closed insures nobody, but still owes, and pays if coins reach it. There is no write-off.
- Coins are conserved in both (tested).

## Decisions

- "Under it": a step above 0 at the year's end. "Roads": every route between two regions, as the local rule has it; what the repair of Tasks 7 and 8 changes in `roads_between` will hold here too.
- `trip_insurer` takes `InsuredTrip` (ends, own guild, standard premium), and `premium_move` takes the most steps, instead of the bare arguments of the plan.
- A guild that keeps another coin is paid through the exchange, the fee inside the premium; its claim is worked out in its own coin. If the exchange cannot reach that coin now, or the premium is worth nothing there, the guild is passed over.
- The member's discount holds with the member's own **merchant** guild, wherever the trip goes. A member of a company's association, and a trip that households insure, no longer get it. Hired rows and pack carriers pay as anyone. Of several memberships of the player the guild that asks least counts.
- On a journey the premium is recorded after the tolls.

## Tests touched

- `merchant_guild.rs`: `a_member_is_a_member_in_the_whole_region_and_not_beyond` stated the old rule; now `a_member_of_the_merchant_guild_pays_less_of_its_premium_for_a_year`.
- `regional_guilds.rs`: asks `trip_insurer` instead of `insurance_guild`. `travel_claim_tests.rs`, `detailed_freight_tests.rs`: name the insurer. `trip_quote.rs`, `web_fixtures.rs`: the new field.

## Checks

- `cargo nextest run -p fes-sim --all-features` with `guild_insurance`, `detailed_freight_tests`, `claim_tests`, `merchant_guild`, `regional_guilds`, `trip_quote`: 73 tests run, 73 passed. After a last edit for clippy in two test files, `guild_insurance` and `detailed_freight_tests` again: 31 run, 31 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- Client: `cargo test -- insur journey route atlas`: 5 run, 5 passed.
- The new tests were written before the code but first failed by not compiling. Instead of a red run one by one, five faults were put into the finished code at once (end of the trip ignored, a poor guild insures, premiums always cover, no reserve kept, the player's premium noted for the households): 11 of the 17 tests of `guild_insurance` failed. The other six, and the three new ones in `detailed_freight_tests`, are not shown to fail.

Not run: the whole suite, the neighbours' suites, the full map, any long run. `write_web_fixtures` was not run, so `web/tests/fixtures/events.json` lacks `"insurer"`.

**Older tests likely to fail:** those with a recorded amount of a premium or claim, of merchants or of the player.
