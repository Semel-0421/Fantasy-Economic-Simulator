# Blind review repairs, section E (order W6)

Branch `claude/blind-repairs-e` from `7e9fe2dc`. Model: Opus, no subagents. Paths under `engine/fes-sim/src/`.

**Result.** E2 to E5 are repaired, each with a test that failed first. E1 is dropped: the code does what the user decided.

| Row | Done? | Test | Commit | Effect |
|---|---|---|---|---|
| E1 | Dropped | none | none | See below. |
| E2 | Yes | `economy::modifiers::tests::an_impossible_number_of_modifiers_is_refused` | `35082711` | A negative count, or one larger than the bytes left (25 a row), is `InvalidLength`. |
| E3 | Yes | `agents::player::tests::a_journey_of_an_impossible_number_of_tiles_is_refused` | `582527f6` | The same for the tiles of a journey (4 bytes each). |
| E4 | Yes | `stats::save::refusal_tests::weeks_of_accruals` | `afc74684` | `validate_records` refuses accruals whose weeks fall or are after the clock. Every place that books an accrual uses the clock's week, so no save of the engine is refused. `carriage.rs` is unchanged. |
| E5 | Yes | `agents::share_income::tests::closing_a_holding_without_a_row_adds_none` | `a3d71c99` | `closed` looks the row up without inserting. Without a row the share is 0; the gain is counted as before. |

## E1: the finding goes against a decision

`Docs/superpowers/plans/2026-12-13-finance-4c-credibility.md`, line 25, **[User 12-13f]**: "The crown's pieces are offered only for what the capped bullion cannot cover; metal the market had no room for is not replaced by pieces and is not offered again that week (X3a)." The 4m plan says the same. `offer_metal` works `lacking` out from `caps` for that reason, and `credibility_emergency::full_market_does_not_send_pieces` checks it: room for 2 units, no piece offered. The repair in the order would break that test.

The decision speaks of room, not of a capital whose market does not trade the metal at all (`capital_cell` -1). There the bullion is not offered either, and no pieces replace it. If pieces should be sold in that case, that is a new rule for the user to decide.

## Checks

- `cargo fmt --check` and workspace clippy with `-D warnings`: clean.
- Default suite (`cargo nextest run --workspace --all-features`) once at `a3d71c99`: 3296 run, 3296 passed, 95 skipped (the default filter).
- Results of a game: E2 to E4 act only when a save is read; E5 differs only for a holding of the player's without a row, where the gain is the same. No separate comparison run was made. No golden records, no bench, no long run. No wasm leftover met.
