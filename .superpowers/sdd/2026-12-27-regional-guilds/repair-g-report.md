# Report of the repair of guild G

Both red tests of the engine run of `be38efc8` were faults of the tests. No code changed.

## Causes, each seen in a run before the change

1. `stats::write_guard_tests::cash_fields_have_no_direct_runtime_writes`: named
   `agents/regional_guilds/names/carrying.rs:73: due.coins += part.coins;` and nothing else. The line
   adds up what a load owes in a map inside `Departure`. The merchants pay it by
   `carriage_payment_at` (`TransferKind::MakersPart`). Exactly this line is now in `allowed`.
2. `requests_player::player_takes_and_delivers_a_request`: the store of the workshop held two lots,
   3 units with a book cost of 120,000 and 9 units with 360,000. Together 12 units and 480,000, so
   nothing is lost. The delivery hands over one lot for each lot of the cart, since a lot carries its
   own seal. The test now adds up units and cost over the lots of the good.

## Checks

- Before: 2 run, 0 passed, 2 failed (the two messages of the engine run).
- After: 49 run, 49 passed: the guard, all of `requests_player`, `makers_answer` (there is no
  `requests_makers`), the unit tests `maker_tests`, `protected_names` and `name_demand`.
- `cargo fmt --check` clean; `cargo clippy --all-targets --all-features -- -D warnings` exit 0.

## Not run

No sweep and no whole suite.

## To know

This branch did not hold `be38efc8` yet, only its parent `e7c1b754`. I merged it first (texts of the
guild design alone). The repair commit holds the two test files and nothing else.
