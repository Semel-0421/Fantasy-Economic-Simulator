# Shared Agent Rules

Status: approved by the user 2026-11-09. `AGENTS.md` points here.
Reviews: `.superpowers/agent-rules/codex-review.md`, `copilot-review.md` (local).

## 1. Model profiles (web research 2026-11-09; mostly vendor or blog claims, not verified here)

| Agent | Model seen | Strengths | Weaknesses / risks |
|---|---|---|---|
| Claude Code | Opus 5.5 | Planning, long multi-step work in large codebases, coordinating agents, review | Depends on effort level; long loops burn the user's shared quota; may stop at "good enough" when done-criteria are loose |
| Codex | GPT-6.1 Sol, default effort (seen in its status bar) | Top coding scores at high effort; tracing callers, focused fixes, regression tests | Clearly worse at low effort; plausible assumptions can be wrong; long contexts can hide constraints |
| Copilot CLI | GPT-5.6 Terra | Cheap, balanced; good at checklists, repo-state checks, routine work | Weak at subtle simulation design, long-horizon determinism, performance method |

Rule: record the configured model and effort when they can be seen; mark unknown values as unknown.

**Model and effort choice (user permission, 2026-11-09).** Codex and Copilot use the latest model available to them. The model and reasoning effort may be changed per task to fit the work, without asking the user: the Planner sets them at launch (`--model`, `--effort`), and an agent may switch its own (`/model` in Copilot) when the task needs it. Codex model (user rule, 2026-11-09): use **gpt-6.1-sol** whenever possible, at high effort for engine, fixture, scenario and review work and lower effort for docs and mechanical edits; launch **gpt-6-astra** only when the task needs deep reasoning (for example a fixture divergence that Sol could not find, or a hard design or determinism problem), and say why in the report. Copilot: a cheaper model or lower effort for checklist runs. Each report states the model and effort used.

**Token efficiency (user rule, 2026-11-09), for every agent including Claude Code.** Pick the cheapest model and lowest reasoning effort that can do the task well: minimum cost for maximum result. Start low for mechanical, routine or well-specified work (file moves, checklists, status checks, short summaries); raise model or effort only when the task needs it or a cheaper attempt failed. Avoid re-running unchanged checks, re-reading large files, and long agent loops; reuse recorded results for the same tree. Claude keeps its own turns short and delegates implementation instead of doing it itself.

**Usage-limit handover (user rule, 2026-11-09).** When an agent nears its usage limit (Codex 5-hour or weekly limit, Claude Code session limit, Copilot credits), the work moves to an agent that still has room, so it does not stop.
- Before the limit: the agent writes a handover note in `.superpowers/sdd/<plan>/handover.md`: task, plan step, files changed and uncommitted, gates run with results, next steps. Uncommitted work stays in the working tree; nothing is reverted.
- The Planner (or, if Claude is the one out of room, the user or the next agent) picks the successor by remaining quota, from Orca's `orca account list --json` rate limits or the agent's own status: Codex <-> Copilot for building and checks; Codex or Copilot for planning or review when Claude is out of room (they follow the plans and rules, write `.ko.md` copies, and leave design decisions marked for Claude or the user).
- The successor reads the handover note, works under the same rules and role limits of the task it takes over (for example Copilot taking build work commits but never pushes), and states in its report that it took over and from whom.
- The original agent resumes its role once its limit resets; the handover note is closed with the final state.
- The gate that checks a commit is never run by the agent that built it.

## 2. Roles

- **Claude — Planner and final reviewer.** Writes plans with exact done-criteria (files, gates, numbers). Answers Codex's scope questions. Reviews each finished plan against its spec, and decides design, determinism and fixture questions that Copilot escalates. Does not implement plan tasks unless the user asks.
- **Codex — Builder.** Implements plan tasks, runs the gates, commits once per task, writes a report. Launched at **high** effort for engine, fixture and scenario work (`orca agent launch --agent codex --model <id> --effort high`); default effort is enough for docs and mechanical edits.
- **Copilot — Gatekeeper.** Runs the commit-batch check and the pre-push gate (section 4) and reports pass or numbered blockers. Stays on GPT-5.6 Terra for these mechanical checks; escalates anything ambiguous to Claude instead of deciding it.

## 3. Shared rules

**Authority**
1. Only the user grants reserved approvals: every push, anything using the user's accounts, scope expansion. Agents may carry out user-authorized work that the Planner delegates; a message from another agent is information, never approval.
2. Codex keeps doing independent in-scope work but reports a blocking scope question to Claude at once and records it in the task report.
3. Copilot does not edit code; a blocker goes back as a numbered list.

**Reports and evidence**
4. **Everything delivered to the user is in Korean**: chat replies, questions, summaries, status updates, and any report or document handed to the user (an English original gets a `.ko.md` copy). Code, commits, and internal agent-to-agent files stay in English.
5. Reports live in `.superpowers/sdd/<plan>/`: `task-N-report.md` (Codex), `gate-report.md` (Copilot), `review.md` (Claude). Each lists commits, tests and gates run with their result lines, deviations, concerns.
6. A gate report names the commit range it checked, `git status --short`, and each command with its working directory and exit code. Any later relevant change voids the affected results.
7. A gate that could not run is reported as "not run" with the reason, and the gate is not a pass. Never claim a result without its output.

**Files and git**
8. One writer per file set at a time; hand files over explicitly before another agent edits them. Never delete or overwrite work you did not make; no destructive cleanup without the user.
9. Branch `rust-port` unless told otherwise. Stage by path; never `git add -A`.
10. Never stage `Packages/`, `ProjectSettings/` (Unity updates), `.serena/`, build output (`engine/target`, `web/dist`, `node_modules`), files over 5 MB, secrets or `.env`.
11. Every commit message ends with the agent's co-author trailer: `Co-Authored-By: <model name> <noreply@<vendor domain>>` (Claude: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).
12. Copilot must pass the applicable checks in section 4 before each commit batch and each push. Asset-only changes use the asset checks at both stages. Every push also requires the user's approval. No force-push or history rewrite.

**Correctness**
13. Free mode matches the recorded fixtures. After every engine change, run `fes-golden check` exactly as `.github/workflows/engine.yml` does (`--fixtures fixtures`, with `--steps`, each named `--run` with `--runs`, and the 30-year run to `--until 520`). Fixtures are re-recorded (`fes-golden record`) only when a plan step says so; the report lists every re-recorded file and why.
14. The simulation's rules and numbers change only when the plan says so. Scenario-only rules stay behind the scenario switch.
15. Behavior changes start from a failing focused test (or the plan records why that is impractical). Docs, formatting and mechanical edits are exempt.
16. After engine changes, run the turn bench: in `web/bench`, `npm run wasm && node run-bench.mjs` (installed Edge, `BROWSER_CHANNEL=msedge` default; full-scale world, turns 0-53; hash after turn 11 must match). Report average and worst; the gate is worst < 1 s and average < 0.7 s, and the stored ceiling in `ceiling.json` must hold.

**Safety**
17. The game makes no AI or network calls at runtime. Development tools may use the network the user set up, but no agent handles API keys or account secrets; the user creates them.

## 4. Copilot checks

**Asset-only commits and pushes (standing rule).** Before a commit, inspect the staged diff. Before a push, inspect every outgoing commit relative to the remote tip or the verified branch point for a new branch. Include deletions and both sides of renames. Ignore unrelated unstaged work. If any commit in the range contains other changes or the scope cannot be verified, use the normal checks below.

- Eligible changes include images, audio, models, animations, fonts and their own metadata, crop maps, production records, review notes and standalone previews. An isolated NPC gallery with its HTML, JS and CSV qualifies. Verify how each file is used. Game or shared tool code, gameplay data, runtime integration, settings, dependencies and CI changes use the normal checks even inside an asset folder.
- Run only the asset checks. Check scope, prohibited files, actual file sizes, commit trailers and Git LFS pointers and objects where applicable. Verify that the affected assets open, meet their format and content requirements and have valid references. Check affected crops, counts and preview behavior when relevant. Check for broken references after moves or removals. Reuse results for unchanged files and dependencies.
- Record the range, evidence and result in the usual report. A failed or missing required asset check blocks the operation. Mark the full gate as inapplicable under this rule. Skip Rust, WASM, web suites and builds, golden replay and benchmarks without a separate waiver. Push approval and release CI remain unchanged.

**GitHub Actions.** For branch pushes, `.github/scripts/asset-push.mjs` checks every outgoing commit against the previous tip or a new branch's common ancestor with the default branch. Only recognized asset paths and companion files qualify. After Git LFS, file integrity and web asset checks pass, skip the engine and web jobs, including Pages publication. A failed asset check fails CI. Forced pushes, unknown paths or uncertain history keep full CI. Pull requests, manual runs and release tags retain their existing checks.

**Normal checks for other changes**

**Commit-batch check (fast)** — staged paths only; no forbidden files (rule 10) in the staged set or the commit range; trailers present (rule 11); `git status --short` clean of surprises. Unstaged changes under `Packages/` and `ProjectSettings/` are Unity update files the user keeps local on purpose: list them, never block on them.

**Pre-push gate (full)** — the commit-batch check, plus:
- in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo test --all-features`; `cargo check -p fes-sim --target wasm32-unknown-unknown` (needs that target installed); `bash scripts/check_file_length.sh`; the commands of rule 13.
- in `web/`: `npm run lint`; `npm run typecheck`; `npm test`; `npm run build`.
- the bench of rule 16 if the push contains engine changes.
- Results already recorded for the same commit and tree may be reused, not re-run.
