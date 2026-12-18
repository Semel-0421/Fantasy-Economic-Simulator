# V44 native handoff to Claude Code · 2026-12-18

[Korean](2026-12-18-v44-claude-handoff.ko.md) · [Execution plan](2026-12-18-v44-claude-plan.md)

## Start here

Until the user's Codex quota recovers, the user assigns Claude Code implementation of non-visual code. This supersedes the role split in Plan A rev 7.2 for this interval. Start with engine tests and contracts. Keep all UI, visual design, assets, text, navigation, web, rendering, and installer presentation untouched. Preserve the native-only direction. Do not restore WASM, add a bridge, or revive a web build. Stop at a presentation dependency and report the missing field, type, example and consumer. Leave unrelated optimization and tuning alone.

This branch carries documents only. Work on separate code branches. Preserve the shared checkout, staged changes and local saves. No code push, PR, publication or merge to rust-port is authorized by this handoff. Record the last completed task and pending changes before transferring ownership back.

## Locate the three inputs

| Input | Exact source | What it establishes |
| --- | --- | --- |
| Published engine | GitHub Semel-0421/Fantasy-Economic-Simulator, rust-port at 3348b71c733dfdacba66e75d00c3fe8f56708a61, PR #6 | Optimization and Plan 2/3 work merged. The engine tree matches 21bf937. It still includes fes-wasm. No Tools/v44 client or completed trade core here. |
| Trade design | [Plan A rev 7.2](https://github.com/Semel-0421/Fantasy-Economic-Simulator/blob/fcc66cb653923755c4f3a7c51232971923cb8b23/Docs/superpowers/plans/2026-12-18-v44-trade-core.md) on claude/v44-backend-review-plan | Read Global Constraints and the current task. See Docs/superpowers/research/2026-12-18-v44-backend/review-plan.md on that same ref for decisions. The plan is separate from rust-port. |
| Native source | Local D:/FES-work/v44-phase3, codex/v44-native-coverage at 5373a63e42bc314a78a7e0094b7ccaecf35cb28d | Native retirement of WASM at 701cfba precedes the client. This clone's origin is a local repository. The native commits are unpublished. |

On Windows verify the last row with `git -C D:/FES-work/v44-phase3 rev-parse HEAD`. Fetch that local branch into an isolated repository if needed. A cloud checkout cannot fetch a D: path. Complete engine-only work there and request access to the pinned source before native integration. Never substitute a web mock or a reconstructed client.

## Evidence before integration

| Stage | Local commits | Delivered and limits |
| --- | --- | --- |
| 3 and 4-1 | 27c4018, fc892a1 | Free purchase, atomic save, map, settlements and sale orders. A purchase advances a week. Same-market resale without bids was rejected. |
| 4-2 and 4-3 | 2357c7d, 4d175a1 | Automatic travel, contracts, company, facilities and warehouse transfers. Acceptance advances time. |
| 4-4 through 4-8 | 72c7e0e | Remaining services and finance connected to the existing command path. |
| 5 through 7 | c18bc78 | Three chapters, reports, navigation and preferences. Preserve the scenario queue. |
| 4 follow-up through 9-1 | 669429d, 5373a63 | Profile protection, help, recovery, offline app and unsigned Windows x64 installer tested on this host with WebView2. |

38 of 39 commands exercised under default rules include controlled prerequisites. Of the last 14, 13 succeeded that way. SetDisclosure rejected by default and worked under a test-only setting. All 39 invalid requests preserved saved state. A staged delivery paid 480 once and returned collateral across reload. Sampled cancellation clicks do not establish receipt cancellation. No claim of natural play coverage, new-engine compatibility, clean-machine installation, physical IME, audio or Steam acceptance.

Use Tools/v44/native/README.md and commands.csv at the native pin. Local evidence under D:/FES-work/v44-phase3/.superpowers/sdd/2026-12-17-v44-native/ includes task-native-coverage-report.md and commands-preintegration.ko.csv. Retain these as the old baseline. Write new results separately.
