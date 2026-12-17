# Prompt for Codex: review and coordinate the V44 backend plan

Launch: `gpt-6.1-sol`, high effort. Branch `claude/v44-backend-review-plan` (based on `codex/v44-backend-plan`, ec92bf3).

---

You are the Builder (see `AGENTS.md` and `Docs/superpowers/agent-rules.md`). This task is **review and coordination only**: no engine or app code changes, no fixture re-recording, no push.

## Read

1. `Docs/superpowers/research/2026-12-18-v44-backend/README.md`: the native V44 4-1 backend requests.
2. `review-plan.md` in the same folder: Claude's review (the user reads `review-plan.ko.md`). Its section 3 lists user decisions D2, D8 and D11 and the dropped questions. **Do not reopen these.**
3. `resale-diag.rs.txt`: the read-only diagnostic behind section 2-R. It ran in a scratch tree where `WholesaleBids`, `WholesaleBids::at`, `ready_room`, `RetailQueue` and `retail_queue_at` were widened to `pub`. Those visibility edits are not part of this branch.

The engine reference is `ec92bf3`; its engine source equals `c95b40f`.

## Do

1. **Check the facts.** Verify section 0 and the support table (section 1) against `engine/fes-sim` at this commit. For each row, say whether you agree. If not, give the file and line. Read the files the review skipped: the second half of `SellGoods::settle` (how several bids become one `GoodsTraded` price), `economy/settlement.rs`, `commands/securities.rs`, `commands/places.rs` and the body of `retail_queue_at`. Confirm or correct the reading of `RetailQueue.units` and `ahead` in section 2-R.
2. **Coordinate with the optimization work.** List the optimization branches and commits still in flight after `c95b40f`, including `opt2/*`. For each build item in the list below, name the files it touches, whether they collide with in-flight optimization work, and whether it can start now or must wait for a merge. Section 4's split into "independent now" and "after merge" is a proposal; correct it where the branches say otherwise.
3. **Break down the builds.** Turn the build list into tasks with done criteria (files, tests, gates), dependency order and an estimated size. Each behaviour change starts from a failing focused test (rule 15). State where `fes-golden check` runs and where a new saved section forces a re-record (section 3, D10).
4. **Draft the two designs the review left open:**
   - the purchase-cancel receipt link (1-8, D11): the lot ids and fields the receipt needs in `CargoTable`/`CargoLot`, refund of total and costs, stock restore, and what "full refund" covers when the purchase drew on a deposit (`pay_from_deposit`);
   - weekly travel legs (2-3, D3): the allowed commands while travelling, cost attribution, refunds on abort, encounters, and the saved state. Propose; do not decide economic rules. Mark every rule change for the user.
5. **Flag** anything in the review that is wrong, missing or contradicts `AGENTS.md`, an earlier `DEC-` entry in `Docs/GDD/03_Decisions.md`, or the README.

### Build list (from the review)

1. `Simulation::apply_now`
2. `CancelPurchase`
3. `TradeReceipt`
4. `RejectReason`
5. `views::trade_board`
6. `views::trip_quote` (merge with E2)
7. `views::settlement`
8. Known quotes, last seen plus age (merge with E3)
9. Weekly travel model (design first)
10. Securities reservation, cancel and failure
11. Wire format for large amounts

## Deliver

- Write `Docs/superpowers/research/2026-12-18-v44-backend/codex-review.md` in English, with sections 1–5 above in order, then a short "Questions for Claude" list. Leave out any question that the review's section 3 already settles or that you can settle technically.
- Commit only that file, with `git commit -m "..." -- <path>` and your co-author trailer. Do not push.
- Report the commit hash, the model and effort used, and any gate or command you could not run, with the reason.
