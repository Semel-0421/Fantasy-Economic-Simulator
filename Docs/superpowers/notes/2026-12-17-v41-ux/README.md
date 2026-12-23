# V41 UX work memo

2026-12-17 · [Korean](README.ko.md) · Ownership recorded, implementation pending

**The user and Codex own frontend work.** Backend investigation is a separate, unassigned backlog. This memo authorizes no engine changes, balancing or outbound assignments.

## Evidence

Under D:/FES-art-1216/ see blind-v38/opinion.ko.md, blind-v40/{A,B,C}/opinion.ko.md and score.ko.md, blind-v40/time.csv and screens.csv. Four V34 free-mode agents each played 520 weeks. Mean first impression was 8.25/10 and intent to continue was 4.25/10. V39 estimated 236 minutes of reading and input per V40 run. Human fatigue, V37 art and production economics remain untested.

V40 B spent an estimated 83.5, 62.2 and 56.5 minutes on comparison, travel and planning. A and C spent 221.4 and 198.2 minutes on finance. Compare input and reading separately on matched tasks.

## Frontend sequence and acceptance

Start from ux-v34/play.html in a future isolated D:/FES-art-1216/ux-v41/ prototype. Preserve V37 art.

| ID | Deliverable | Acceptance |
|---|---|---|
| F01 | Prioritize net profit at sale confirmation and in records | Bread +400 G less 450 G freight shows −50 G before confirmation. Cheese cases show +306 and +270 G. Separate price movement, spread and net. |
| F02 | Show eligible buyers, transit stops and freight before purchase | Identify Greyfen's restriction and choose an alternative before buying. |
| F03 | Refresh chart history | Show weekly changes where adjacent observations exist. Keep gaps explicit after travel and restore. |
| F04 | Continue selling remaining cargo | After wheat, sell or retain cheese without re-entry. |
| F05 | Distinguish preview, reservation and settlement | Show confirmation key, locked price, reserves, effective week and one selected order versus two overall. Cancel releases funds. |
| F06 | Connect comparison, research, planning and loading | Keep cost and result on the same candidate and reduce navigation. |
| F07 | Suppress repeated interruptions and compare alternatives | Alert again when net changes sign. Preserve weekly move and wait choices. |
| F08 | Restore product and city selection | Page, scroll, focus and details agree after review, cancellation and return. |
| F09 | Reduce repeated finance text | Highlight changes. Keep ledger figures together, charts separate and cash, deposits and reserves distinct. |
| F10 | Separate leg, journey and year | Match scope and period for estimates, realized results and unsold cargo. |
| F11 | Link long routes to the map | Find both ends of a 520-week history and return to the ledger. |
| F12 | Distinguish missing quotes from small gains | Test unknown, zero and sub-silver separately with F06. |
| F13 | Reveal ranks, awards and goals gradually | Show eligible goals and next conditions without crowding onboarding. |
| F14 | Link inventory to disclosed news | Open relevant stock and buyers. Never fabricate opportunities. |

## Backend investigation

V34 findings are hypotheses. Define keys by item, city, company and week, publication times, currency precision and allocation policy first. Quantities use units, prices G/unit, results G and periods weeks. Exclude golden hashes and performance runs.

| ID | Scope and requested evidence | Consumers |
|---|---|---|
| B01 | Reconcile sales less cost of goods sold and allocated freight across mixed cargo and legs. Separate fees. Sold, remaining and other allocations sum to freight paid. Avoid double counting. | F01, F04, F10 |
| B02 | Verify eligibility by city, item and week, restriction reasons, route costs and quote dates. | F02, F06, F07, F12 |
| B03 | Compare observation and disclosure weeks, price and missing reasons across travel and restore. Route rendering faults to the UI. | F03 |
| B04 | Trace liquidity, instrument and order IDs, quantity, reservations, cancellation, fills and available funds. Lock this week's price and quantity and apply once after next-turn calculation. | F05, F09 |
| B05 | Compare the same instrument's three-week repeat rate and valid pair count with other lags. Separate mock and engine data. | Finance |
| B06 | Compare earnings, dividends declared and paid, price and release dates. Reconcile dividend cash receipts. | Finance |
| B07 | Compare production, consumption, shortages, stocks, regional spreads and opportunities after freight. | Trade |
| B08 | Check competing orders, hiring, independence and repeat relationships. Expose only disclosed event IDs and details. | News |
| B09 | Check pre/post-event prices, demand and stock, public week, product and city. | F07, F14 |
| B10 | Check annual wealth ranks, awards, titles and staff development eligibility and history. Distinguish unavailable from undisclosed. | F13 |

## Handoff and verification

Start at F01 with labeled examples while B01–B04 remain open. Record backend reproduction conditions, observations, available fields, gaps and ownership. Leave live integration unverified until checked.

Goods trade immediately without per-turn quantity or count caps. Limit non-ledger data to five visible items across the screen. Avoid nested scrolling. Test keyboard-only and mixed input separately at 1280×720 and 1600×900, including Korean search, cancel and focus restoration.

Compare matched tasks before three independent 520-week free runs using the same eight scores and separate comments. Track misunderstood results, repeated searches, interruptions, inputs, estimated reading and intent to continue. Shorter sessions alone do not establish improvement.
