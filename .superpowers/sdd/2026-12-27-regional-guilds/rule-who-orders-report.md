# Decided rule 1: who orders decides, not which good (belongs to R8, package D)

## Please look at these first

1. **Your counts take the inputs without the aids; the code opens both.** "For every input it consumes" is 14 more kinds of order in era 1 and 87 in all eras when only the lines `in` are counted (17 and 102 more were open by their good already). An aid is ordered by the same line of the same workshop, so it is open too: 4 more kinds in era 1, 57 over all eras. Were the aids to wait, a bakery's `rune_gears` would come three weeks late and only its grade or output would suffer, not the bread itself. One condition in `serves_necessity` if you want them out.
2. **It is asked once, when the order is made**, as the rest of the right. A workshop that changes its method keeps what its open orders were given. No type in the data makes a necessity in one era and none in another, so today this changes nothing.

## Built

- `regional_guilds/types.rs`: `serves_necessity(world, db, order)`: the good is a necessity, or the poster is a workshop and `FacilityTable::recipe_of` (the recipe of its present method) puts one out. `first_right` takes the order instead of its good and week.
- `requests/least.rs::open_entry`: the one caller, one line.
- No key, no saved field, no coin moves.

## Tests

New: `tests/first_right.rs` (3), one place with a bakery, a toolsmith and a mill under closed guilds:

- `an_outsider_fills_a_bakerys_orders_in_the_first_week`: flour, and `aether_fuel` for a bakery of the third method; the player brings the whole order in week one.
- `the_chain_is_not_followed_further_down`: iron and grain wait three weeks, and the player is refused in the first.
- `a_workshop_of_the_player_orders_like_any_other`: its flour is open at once, its grain waits.

The first and the third were red before the rule. The second is what held already and must go on holding.

No older test was changed.

## Checks

- `first_right`, `guild_types`, `one_board`: 27 run, 27 passed.
- `cargo fmt --check` and `cargo clippy --all-targets --all-features -- -D warnings`: clean.

Not run: anything else.

## Older tests that may turn red

The same as for R8, in the other direction: merchants and flows now reach orders of bakeries, dairies, tailors and the like three weeks sooner under a closed guild.
