# Hand-over: the pre-balance build stage, from Claude to Codex (2026-12-30)

**Why.** Claude's weekly usage limit is nearly spent (96 % on 12-30; it refills on 2027-01-02 at 19:00 KST). The user ordered on 12-30: Claude works on in a token-saving way as far as it can, and where it has to stop, Codex takes the work over from this note. Codex starts only when the user says so. Until then Claude's stage coordinator keeps sections 2 and 8 current at every join.

**What you take over.** The engine build stage that comes before the balance patch stage: building the remaining packages of the plans below, having them reviewed, joining them into `rust-port`, writing the log. Not yours: the decisions of section 6, the client design work (`codex/v44-m3-design`, a separate session that this note does not touch), art assets as before.

## 1. Read first

- `AGENTS.md` and `Docs/superpowers/agent-rules.md` (rules 1, 9 and 12 above all).
- `Docs/superpowers/research/2026-12-23-decisions-and-patch-log.md`: every decision, join and balancing note of this stage. Where a plan is older than a log entry, the log entry holds.
- The plan of the package you build and its design under `Docs/superpowers/specs/`.

## 2. State (`rust-port` at `0e01c2f1`)

| Plan (`Docs/superpowers/plans/`) | Joined | In flight | Left |
|---|---|---|---|
| `2026-12-27-participant-dispositions.md` | all (last: package H, `c6f9971d`) | none | none |
| `2026-12-27-regional-guilds-opinion-hedge.md` | all (G `6826eeb0`, H `c6f9971d`) | none | none |
| `2026-12-27-splendour-and-voice.md` | A to D, S1 to S9 (joint close `0e01c2f1`) | none | none |
| `2026-12-27-building-race.md` | A to E, K1 to K11 (joint close `0e01c2f1`) | none | none |
| `2026-12-27-era-change.md` | A to H built (Task 25 `d719c9b5`) | none | balancing with the user after the stage |
| `2026-12-30-npc-company-founding.md` | A to D (`e0faad37`), E (`a8272ba8`), F (`ae07f6f9`), CF1 to CF27 | none | none |

Which tasks a package holds: the table "Packages" of each plan. Work in flight lies on pushed branches (a work branch is pushed after every commit): `git branch -r --sort=-committerdate` and the open draft pull requests show them.

## 3. Order

**Build completed 2026-12-31.** The sequence below records the original handoff order. No build task remains in the six plans in section 2. For follow-up decisions see sections 6 and 8.

1. Splendour B: done (joined 12-30).
2. Splendour C and D, building race C, D and E, in plan order. Two builders work side by side only on disjoint files.
3. NPC company founding: packages A to D as one join, then E, then F. The plan text has had its one review (12-30) and is corrected. Never beside era package F: both change the code of investment, lending, closing and income tax.
4. Era change E to H (E shares no file with the NPC company plan, F does).
5. Last of the stage: S9 and K11 as one package ("all rules together, texts"), after everything above.

After the stage, with the user: the golden records once, the balancing, the save hardening.

## 4. How a package goes

- Branch from `rust-port`. Tasks in plan order, test first as the plan says. Commit by path, never `git add -A`. Push after every commit. No force-push.
- Review before the join, by the other side. Open a review-only draft pull request (branches `review/<package>-base` and `review/<package>-head`, never merged) whose body holds the whole brief and the code outside the diff that the change depends on. A Gemini reviewer comments on it by itself (first line `PASS` or `BLOCKED`). Check each finding in the code before acting on it. Other reviewers on 12-30: `agy` with a Gemini model is out until about 2027-01-05, `agy` with the Claude model is back at about 18:00 KST on 12-30, Claude Code is back on 2027-01-02 at 19:00 KST. Never a pay-per-use API key.
- Join: the reviewer's PASS and the green engine check of the review head. Then a local `--no-ff` merge with `rust-port` as first parent, pushed. Then a log entry in both languages (decisions, changed behaviour, balancing notes), pushed straight to `rust-port` with `[skip ci]`.
- Tests check technical faults mechanically. A test that pins recorded numbers of the economy is removed, not repaired. Local runs of at most ten minutes (16 GB of memory, builds on drive D). Longer runs, benches and 10- or 30-year runs need the user's yes.
- A plain fault or data leak seen on the way is repaired at once and logged. Ask only when the repair collides with the design.

## 5. Decisions in force that a plan may not show (details in the log)

- Requests of places and building sites are opened in the lowest grade a recipe makes. If the market does not carry that grade, today's grade stays.
- Treasure bought through a request goes into the households' treasure of that market. Such a request orders one week of the gap.
- The licence fee of a technology counts in a company's yearly cost (the owners' show spending, in splendour B).
- NPC company founding: section 16 of its design holds what the plan settled after the approval.
- These plans are built right before the balance patch stage. Approved rules and values are not changed without the user.

## 6. Not yours to decide

What the user reserved: publication, new or changed rules and values, long runs, deletion beyond build output, account and permission settings. Collect such points in section 8 and put them to the user one at a time. A balancing finding is written into the log, not acted on.

## 7. Not checked by the lead at handoff

- The body of the NPC company plan (27 tasks) was not read through by the lead and has had no review. Its interfaces are uncompiled, its line numbers are those of 12-30.
- The joins of splendour A and era D were not read again by the lead: reviewer PASS and green checks, by the coordinator's report.

## 8. Notes of whoever holds the stage

Newest first: date, who, what was joined or decided, what is open. Claude reads this section when it comes back.

- 12-31, Codex — Joined the shared S9 and K11 package at `0e01c2f1` after Gemini #164 and checks. All section 3 build work is in rust-port. The full-map mean rose 22.3%. Inspect request posting first. The user retains balancing, further long runs, golden records, save hardening and publication.
- 12-31, Codex — Joined the build of era change H in `d719c9b5` after Gemini review #163 and checks. In three 40-year runs only one node finished, in year 39. No adoptions. Keep later-era experiments and balance values for the user. S9 and K11 are the last package. The user authorized one full-map comparison before and after.
- 12-31, Codex — Joined era change G in `6a7d3e36` after Gemini review #162 and engine and web checks. H has approval for one two-year output check, one small five-year run without research and the three forty-year seeds. One repeat of just the five- and forty-year runs was authorized for physical stock. Record findings before balancing.
- 12-31, Codex — Joined era change F in `22a0d48d` after Gemini review #161 and engine checks. Task 23 starts G with the era curve, research and linked indices. The first mine and closed plots await later balancing.
- 12-31, Codex — Joined era change E in `50288b64` after Gemini review #160 and engine checks. Task 19 starts package F with the first aether mine. The NPC company changes are already joined. A later balancing review can measure how often owners prefer quality to nodes.
- 12-31, Codex — Joined NPC company founding F in `ae07f6f9` after Gemini review #159 and the engine checks. All four forms are in place. The work continues with era change E to H and then S9 with K11. Long runs and balance changes remain with the user.
- 12-31, Codex — Joined NPC company founding E in `a8272ba8`. Review #158 passed Gemini and engine checks. A regional guild can bring families together for a workshop. The guild view reports company ownership and the largest owner. Next come F, era change E to H, then S9 and K11 together.
- 12-31, Codex — Joined NPC company founding A to D in `e0faad37`. Gemini passed the four draft reviews (#154–157), with tax, custody and creditor-order repairs. The engine checks and web checks passed. Next come guilds, shares, era change E to H, then S9 and K11 together. Long runs and balancing remain with the user.
- 12-30, Claude lead: the user decided that postal fees and collection commission of a bankrupt company follow its liability (unlimited members bear them, otherwise waived; log entry "fees of a bankrupt company"). The exemption for every company in NPC company package A is to be replaced; not yet built.
- 12-30, Claude coordinator: NPC founding A passed its review (PR 154, four minor findings, repaired together with B); B is ordered. Package C must not forget `heir_of` for a closed company (C-m of the plan).
- 12-30, Claude coordinator: NPC founding package A (CF1 to CF6) is ordered. Its commits lie on `claude/upbeat-brown-1057qd` after the merge of `rust-port`; packages A to D join together, so nothing of it goes to `rust-port` before D.
- 12-30, Claude coordinator: building race D and E joined (`7fc7760b`). Of that plan only K11 is left. Next: the NPC founding plan from CF1; nobody has begun it.
- 12-30, Claude coordinator: building race D and E (K8 to K10) are built and in one review (pull request 153). Next after their join: the NPC founding plan from CF1; nobody has begun it.
- 12-30, Claude coordinator: building race C joined (`832c7605`); K8 to K10 are being built.
- 12-30, Claude coordinator: building race C (K4 to K7) is built and in review; K8 to K10 are ordered at the same builder.
- 12-30, Claude coordinator: splendour D joined (`4b604c75`). Of the splendour plan only S9 is left.
- 12-30, Claude coordinator: splendour D (S8) is built and in review. K8 of the building race shares no file with K5 to K7 and may start as soon as splendour D and K4 are in its base; it is not ordered, so that what is left of the limit goes into K5 to K7. If those stop half-way, go on from the last task commit on the branch.
- 12-30, Claude coordinator: splendour C joined (`5e0ada9b`).
- 12-30, Claude coordinator: splendour B joined (`c2b794fd`). The client line had joined on its own shortly before (`69d39c00`, pull request 144: also the opening coin supply by starting era in `engine/fes-data`), so the joined tree is not the reviewed one in those files; they do not touch. The engine check of `rust-port` on `c2b794fd` runs both together: look at it once.
- 12-30, Claude coordinator: the plan of NPC company founding had its one review (pull request 149, held back with three findings, all true) and is corrected; it needs no other review before package A. The repair of the red test of splendour B is on the review branch: the rule was right, only the test waited for a price fall.
- 12-30, Claude coordinator: `test (1)` of splendour B is red because `private_banks_products::cover_premium_and_claim_use_bank_capital` waits 104 weeks for a price fall in the sample world, and with the new purchases none leads to a claim. The builder of the building race finds out first whether a claim is still paid when the state is set directly, and then rewrites the test (or repairs the rule). It is the first new commit on `claude/upbeat-brown-1057qd`. Take commits off the two builders' branches one by one (cherry-pick); never merge a branch whole, for both carry old measurement files under `.superpowers/sdd/m3-after/` that do not belong in `rust-port`.
- 12-30, Claude lead: note written. Splendour B is red in `test (1)`; the coordinator is told to find the cause.
