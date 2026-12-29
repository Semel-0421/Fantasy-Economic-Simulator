# Repair of package P6 on the joined tree

**Cause of the seven red tests, in figures.** When `sell_out` buys, in week 52, the households of nation 1 hold 23,904,931 coins on `rust-port` (`f8287f34`) and 24,201,209 on `fa702ff0`: 296,278 more, so no coins went missing. The metal is dearer: raw solith stands at 55,646 there and at 65,636 here, and the crown's 388 units ask 21,590,648 against 25,466,768. The two price paths are equal until week 41 and part in week 42, when one unit on the shelf is bought in one world and not in the other; with so thin a shelf one unit moves the price by 12 to 17 per cent a week. It is the course of the sample world, not a fault of a rule.

**The scene states its coins itself.** `sell_out` (`tests/common/pressed.rs`) lends the test's own account the price of each lot through `credibility::add_supply` (which keeps the supply, the supply at the start and the ledger's first row in step) and takes the same sum back from the capital's households once the crown's proceeds have been drained to them. The people's cash and the price of metal no longer decide anything. The sum is not smaller, and the money, ledger and metal identities stay exact.

**Memberships.** `player_membership` is now `player_memberships`: every merchant guild paid for this year is weighed by `cheapest`, so one whose coin the exchange cannot reach drops out without hiding the next. `InsuredTrip::own` is a slice. New test `guild_insurance::a_membership_no_coin_reaches_hides_no_other` (failed first: 180 asked where a member pays 126).

**Carry over in this order:** `7d067793` ("A trip asks its two guilds for their terms, not all", on my branch since the repair of Task 12, not yet on `claude/dispositions-p6-moved`), then this commit. Both apply there without conflict.

**Checks** on `fa702ff0` + `7d067793` + this commit: the modules `credibility_views`, `credibility_debasement`, `credibility_hoards`, `credibility_recoinage` (all users of `press_nation` and `press_year_end`), `guild_insurance`, `merchant_guild`, `regional_guilds`: 138 run, 138 passed; fmt and clippy clean.

**Older tests touched:** `merchant_guild::a_member_of_the_merchant_guild_pays_less_of_its_premium_for_a_year` and `regional_guilds` (one call) follow the changed signature; `tests/common/pressed.rs` as above.
