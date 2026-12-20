# Plan 4 independent handoff, 2026-12-21

This is a static review. No lane was joined. Paths below are relative to engine/fes-sim unless stated otherwise. P0 reviewed 42af9b35..d7a2f81a separately. It blocked B3 on the melt purchase limit and on web time budgets. Keep the B4 base frozen until the lead resolves the dependency. Neither this review nor a builder's test result signs off a push.

## P2

- N1, d1ce1223..d61206be, ready with coverage follow-ups. In fund.rs the largest count with floor(count × price / scale) <= cash is floor(((cash + 1) × scale − 1) / price). Widening before addition and multiplication, limiting the result to i64::MAX and retaining the positive payout guard address the reported edge. Check a partial redemption and its short event separately. The finance probe runs after agents.finance at the same order by ID and selects the recorded turn. It checks the sum, sharing fund_value with production, so it cannot detect an omitted term inside that evaluator. WorldState::read_component guards single and bulk reads, including rollback. Testing helpers calling read directly are not save loaders. Version 4 alone is admitted, including refusal of v2. Add a future-version and a single-section case if expanding coverage. The four v3 start saves from the immediate parent match the new blobs with just the version byte replaced. Only world_hash changes in those turn0 JSON files. The 232 test passes are the builder's report, not an independent run.
- H5, 997416ae. Exact strings alone did not solve the lost preview reason. d906f069 preserves code, arguments and text. The native client reads the live report before serialization. An event JSON round trip still loses code and args. Keep the event contract until after M2.
- H5, a635c6e0. src/agents/requests/post.rs:223,277,416 uses the recipe cap. Production uses the actual draw (production/job.rs:459–469,569–588,620–643). With Mid specified, only Low available and a Low output, a quality aid can be ordered, paid for and left unused because the realized gain is zero. Use a consistent feasible-input estimate for existing facilities if approved. investment.rs:573–595 models a prospective facility without an actual store and can retain its stated recipe assumption. Decision pending.
- H5, 464d01f9. bank_system.rs:621–644 fills remaining room in descending spendable order, ties by index. With need 9 and weights [10,1,1,1,1,1,1,1,1,1], it yields [9,0,0,0,0,0,0,0,0,0]. economy/coinage_split.rs:31–40 distributes one residual unit per eligible nation in the minting allocation. C5 and C2a serve different purposes. Keep the current distinction pending a design decision. H1 and H2 still need independent review.

## N3 credit sources

Code d1ce1223, design 1169c489, Docs/superpowers/specs/2026-12-20-unified-stock-market-design.md:49–50,57,93. K1 limits funding to capital and eligible term money. K2 excludes state lending on assets and state-imposed terms. S2 specifically requires private shortfall credit. Findings concern the new design, not a claim that original 4a failed its original policy-loan rule.

1. src/agents/private_banks/lender.rs:46–51,202–227,338–357 permits a national lender out of BankReserve above target. commands/bank.rs:49–83,252–281 admits companies. agents/bank_npc.rs:70–97,398–446 also admits secured facility and merchant credit. This is a K2 conflict.
2. agents/shorts.rs:157–176,314–326,339–350 finances forced cover after deposit and player coins through BankReserve and a national loan. Manual cover disables financing (commands/securities.rs:539–545). K2/S2 conflict.
3. agents/share_capital/companies.rs:149–172 draws any uncovered short payment from BankReserve. Trace companies.rs:840, production/upkeep.rs:291, ventures.rs:92 and share_capital/write_off.rs:82. These additional callers share the same defect. No fourth independent source identified.
4. The three paths transfer existing money. No demand-deposit diversion or money creation identified there. Private lending draws eligible term rows and capital (private_banks/term.rs:359–365,764–773). Margin uses capital only (asset_markets.rs:405–415,447–458). Bills use free private capital or eligible guild cash (credit/secured.rs:219–227,323–344). Guarantees reserve group capital (private_banks/guarantee.rs:23–29,44–55).
5. engine/fes-data/src/config/groups_and_banks.rs:35,37 and asset_markets.rs:27,60 load loan_to_value, margin_call_share, short_call_share and market_credit_share globally. K2 allows common lender practices. Shared storage alone does not establish a state mandate.
6. K1 permits, but does not require, margin lending from term funds. Keep both margin_draw_never_uses_term_money tests under current rules. If a maturity is introduced, update tests/private_banks_margin.rs:100 to test eligible and ineligible maturities. Keep tests/private_banks_term.rs:106 as a no-maturity exclusion and rename it accordingly. Weekly backing and exposure limits were not measured.

## N2 and N4

- N2 is the separate documentation commit 863d5922 on codex/gdd-bank-v4. Only Docs/GDD/02_Data_Formats.md:270 changed. No mandatory separate changelog entry was found.
- N4 at d61206be already has both examples. src/stats/disclosure_tests.rs:541–675 checks the two deliveries, external revenue 60, closing cost 36 against legal cost 60, and realized cost 24. Lines 677–771 preserve cash transfers of 100 and 2 and an accrual of 5, eliminate matched positions of 105 and interest on both sides, and leave fee 2 and cash 98. No duplicate tests added or run.

## N5 | A d61206be + B d7a2f81a

```diff
--- engine/fes-sim/src/commands/licenses.rs (A)
+++ proposed
@@ imports
-use crate::agents::policy_system::{POLICY_LICENSED_GOODS, POLICY_MINTING};
+use crate::agents::policy_system::POLICY_LICENSED_GOODS;
 use crate::agents::private_banks::lender::reduce_loan;
 use crate::agents::private_banks::lender::LenderId;
@@ Lobby
-        if self.policy > POLICY_MINTING {
+        if self.policy > POLICY_LICENSED_GOODS {
--- engine/.config/nextest.toml (B)
+++ proposed
@@ profile.long
+| test(/reserve_coins_and_shares_hold_for_thirty_years_seed_[123]$/)
 | test(/money_long_seed_[123]$/)
 | test(/treasure_is_saved_and_loaded_and_identities_hold$/)
 | test(/treasure_does_not_wear$/)
 | test(/path_bounds_coins_with_transmutation$/)
--- engine/fes-sim/tests/web_fixtures.rs (A counts after keeping both sample sets)
+++ proposed
@@ write_web_fixtures
-    assert_eq!(commands.len(), 49, "one sample per PlayerCommand variant");
+    assert_eq!(commands.len(), 50, "one sample per PlayerCommand variant");
@@
-    // 59 listed event types + 4 samples of the three generic variants + 3 scenario events.
-    assert_eq!(events.len(), 59 + 4 + 3);
+    // 61 listed event types + 4 samples of the three generic variants + 3 scenario events.
+    assert_eq!(events.len(), 61 + 4 + 3);
```

Proposed hunks for review, not an applied patch. Keep A's world-aware partial repayment, reduce_loan and refreshed balance in BuyShip. B removes the minting policy. Keep B's existing 120s × 10 timeout override for coinage_policy. Neither schedule nor timeout grants permission to run long tests. Retain A's TakeUpRight, events_g (BankRecapitalised, LoanWrittenOff, FundRedemptionShort) and privateBanks.json. Retain B's BuyMiningRight, CurrencyMinted.coins and replacement of MintingPolicyChanged by MiningRightGranted, MiningRightLapsed and NationMinted. Totals for these heads only are 50 commands and 68 events.

Suggested order after approval, not executed:

1. Resolve P0 and establish the approved B base. Integrate the B1 fix before its test tightening. Resolve aid versus production/job.rs and job/output.rs once with one owner. Finish B4. On A retain the scenario and review fixes. Bring the client helper chain a4f1b7b0, 22667178, 997416ae (receipt and outcome serde, wire snake-case code and ordered pairs) before d906f069 (typed preview, caller changes, JSON pins). Check web error schema and native consumers. Keep CommandRejected skips.
2. Recompare actual heads. Join B into A under the integrator. Reconcile code, tests, registration and schemas before generated data. Keep the union of system removals in the clock-only test, including agents.private_banks, economy.mining_rights and economy.treasure. Reconcile TURN0_KEYS with the actual sorted components.
3. Rebuild web samples through write_web_fixtures on the joined tree. Inspect commands, events, privateBanks, exchange, statement, turn_report and command_preview. Revisit the counts after B4.
4. A adds the banking layout including private banks v4. B adds coinage, mining rights, treasure, metal flows and map/data changes. Neither side's start.save or turn0.json can represent both. At the authorized milestone use fes-golden record on a disposable fixture copy for data/build and regenerate the run pairs for Default_Seed1_ThirtyYears, Default_Seed2, Default_Seed3 and NoBills. Even --runs --run NAME --until 0 may rewrite turns.json. Select only the intended outputs. Leave long recordings for explicit approval.
5. Check tests/build.rs for the initial world value, ordered keys, save body and round-trip identity. agents_society.rs checks unsaved lod/trip state. world_module.rs compares world.roads with the initial save. Regenerate their fixture inputs and inspect any changed section expectations rather than copying a lane's bytes. No hard-coded replacement was identified for the latter two. No trial merge, re-recording, benchmark, simulation or long test was performed in this review.
