# Task R2: The merchant guild's halls and members (MG2)

## Please look at these first

1. **Package P3 was not in `rust-port`** when R2 began (head `98ac9ee3`); its review was still open. The branch now holds `rust-port` up to that head, with P2 and P5. The conflicts with P3 in `tests/` are still to come. The only conflict of this merge was the list of imports in `policy_system.rs`; both sides stay.
2. **The native client needs two changes** (not touched, it is not in the plan's list). It still compiles, but:
   - `services.rs`: the guild desk lists guilds whose `node` is the player's place, so it lists none. It must compare the region.
   - `services.rs` and `region_tests.rs`: `guild_hall_holder` now takes a **city**. The client still passes the number of the guild, so it would show the wrong hall. `guild_hall_cargo_moves_both_ways_after_restore` will be red.

## Built

- **Halls:** the holder of a hall is `(3 << 28) + city`. `MoveGuildHallCargo` uses the hall of the city the player stands in; its form is unchanged. Each hall has today's room for itself.
- `halls_of`: the cities of the region for the merchant guild, none for a craft guild. The command asks it, so a craft guild's member is refused with "Only the merchant guild has a hall."
- **Joining:** either kind, in any city of its region, at today's fee. Not in a village, as before.
- **Insurance discount:** a member of the merchant guild has it from every place of the region (`member_here`).
- **Licences:** `GroupTable::recommends`: a craft guild for its own trade, the merchant guild for each trade with a craft guild in the region.
- **Books:** the player's collateral and a seizure take each hall at the market of its own city.

## Decisions

- `guild_hall_of` is now `guild_hall_city`, because its answer changed from a guild to a city. No reader of the old meaning can stay by accident.
- `a_seized_guild_answers_with_all_its_halls`: goods in a hall belong to the player and no guild is ever seized, so I read it as "a lender who seizes the player's goods reaches every hall".
- **A village that belongs to no city** now has the discount too, if it lies in the region. Before, only a city and its villages had it.
- **Not in the plan:** a save is refused if a membership names no guild or a hall stands outside a city (`GroupSystem::on_loaded`). Both numbers index tables, so a bad one would stop the game later.

## Tests

New: `tests/merchant_guild.rs`, the six of the plan and four more (room of each hall, price of each city, the two refusals at load). With an empty `halls_of` all ten were seen failing before the code was written.

One of them, the seizure, also failed in its first form for a fault of its set-up: nobody in the test world bought the good. It now has a dealer in each city and a good that people buy. In that form it was only seen passing.

Changed:
- `money_commands.rs`: the guild is found by region (the test R1 left red).
- `disclosure_tests.rs`: the hall's number is a city.
- `systems_banks.rs`: eight helpers are open to the new file; no test changed.

## Checks

- `cargo nextest run -p fes-sim --all-features merchant_guild player_actions_conserve_money group_statement_values_inventory regional_guilds`: 27 tests run, 27 passed.
- After the merge, before R2: `bank_types policy_system regional_guilds`: 29 run, 29 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: any other test, the whole suite, the full map, the native client.

Older tests that may turn red: `settlement_view` and `preview_equals_applied` (both join a guild), `player_commands*` (licence prices), and the two of the client above. `bridge_tests.rs` of the client looks for a guild at a place too.

## For the next task

Nothing in the engine asks for the city of a guild any more. The joined packages P2 and P5 read no guild by its place.
