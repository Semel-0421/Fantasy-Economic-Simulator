# Report: the client's callers of the guild place

Closes package A of the regional guilds plan. All in `Tools/v44/native/src`.

## A fault of an earlier task, repaired here

**Since `a033d0a8` (task K1, bills of materials) the client could load no world:** `buildings.csv: 'temple' is missing.` The engine asks for the file where tiles hold the roads, and the client names its embedded files one by one in `trade.rs`; K1 did not add it. One line more there. It is outside the lines you named, but without it neither the client nor any test of it runs. `rust-port` and the head of P3 do not have the file, so they are not affected.

`research.csv` is not embedded either, on `rust-port` as here. It is optional, so nothing fails, but the client plays without the tree of finds. Left as it is; I propose to add it with the next package of the era change.

## Changed

- `services.rs`: the desk lists the guilds of the region of the player's place, both kinds, and reads the hall of the city. Joining is offered when `JoinGuild` passes its check, no longer by the fee alone: a village would else offer what the command refuses. A craft guild has no hall option, because each option already passes the check of `MoveGuildHallCargo`.
- `region_tests.rs`: the hall test finds the merchant guild and its city. New: `the_guild_desk_shows_the_region_and_a_hall_only_for_its_merchants`, with the player a member of every guild of the region.
- `bridge_tests.rs`: a place suits the need "guild" when it is a city with a guild in its region.

No layout and no text changed.

## Story

No chapter joins a guild: neither `data/scenarios/*.ron` nor the scenario code of the engine names one.

## Checks

- `cargo test --manifest-path Tools/v44/native/Cargo.toml -- guild`: 2 run, 2 passed.
- `cargo fmt --check` in the client: clean.

Not run: any other test of the client, clippy there, and `commands-live.cjs`, which asks for the need "guild", joins the first guild offered and then expects a hall. The merchant guild is the first row of each region, so it should still find one.
