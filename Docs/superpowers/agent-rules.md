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

**Delegation and model choice (user rule, 2026-12-09).** Split independent work among parallel subagents when it reduces total elapsed time or effort, including setup, coordination, resource contention and likely rework. Batch short checks locally. Give each helper fresh context, its goal, essential constraints, owned paths and an acceptance check. Assign one owner per check and disjoint paths to writers. Serialize dependencies and work competing for a build lock, browser output directory or other bottleneck.

Use the latest available lightweight model at low effort for repetition, ordinary web searches, data collection and fixed verification commands. Choose a stronger model or higher effort directly when the task needs deep reasoning, such as design, determinism or explaining conflicting evidence. Escalate an unresolved part with its evidence and reuse completed work. Choose at dispatch without asking again; record the model and effort when visible. The profiles above are historical observations. The role and approval rules still apply, including explicit user approval before launching Claude workers.

**Usage-limit handover (user rule, 2026-11-09).** When an agent nears its usage limit (Codex 5-hour or weekly limit, Claude Code session limit, Copilot credits), the work moves to an agent that still has room, so it does not stop.
- Before the limit: the agent writes a handover note in `.superpowers/sdd/<plan>/handover.md`: task, plan step, files changed and uncommitted, gates run with results, next steps. Uncommitted work stays in the working tree; nothing is reverted.
- The Planner (or, if Claude is the one out of room, the user or the next agent) picks the successor by remaining quota, from Orca's `orca account list --json` rate limits or the agent's own status: Codex <-> Copilot for building and checks; Codex or Copilot for planning or review when Claude is out of room (they follow the plans and rules, write `.ko.md` copies, and leave design decisions marked for Claude or the user).
- The successor reads the handover note, works under the same rules and role limits of the task it takes over (for example Copilot taking build work commits but never pushes), and states in its report that it took over and from whom.
- The original agent resumes its role once its limit resets; the handover note is closed with the final state.
- The gate that checks a commit is never run by the agent that built it.

## 2. Roles

- **Claude — Planner and final reviewer.** Writes plans with exact done-criteria (files, gates, numbers). Answers Codex's scope questions. Reviews each finished plan against its spec, and decides design, determinism and fixture questions that Copilot escalates. Does not implement plan tasks unless the user asks.
- **Codex — Builder.** Implements plan tasks, runs the gates, commits once per task, writes a report. Use section 1 to distinguish routine checks from diagnosis for engine, fixture and scenario work.
- **Copilot — Gatekeeper.** Runs the commit-batch check and the pre-push gate (section 4) and reports pass or numbered blockers. Uses the latest available lightweight model at low effort for these mechanical checks; escalates anything ambiguous to Claude instead of deciding it.

## 3. Shared rules

### Automatic skill use by Codex and Claude Code

When planning, implementing, testing or reviewing work within your role, read and apply the matching installed `SKILL.md` without waiting for a user prompt. Use both skills when both conditions apply.

- Use `property-based-testing` when defining or checking invariants across inputs or action sequences, including transaction balances, inventory conservation, rejected operations, rounding boundaries and save/load round trips.
- Use `tauri-v2` for Tauri 2 native integration, including Rust commands, IPC payloads and errors, events, channels, capabilities and desktop build configuration.

Project rules take precedence over skill examples. Existing approval and test limits still apply. If a skill is unavailable, report the gap and continue the work that can be done without it.

For work affecting the public title, introduction or gameplay described there, use [DEC-152](../GDD/09_Title_and_Pitch.md) to plan and review the change. Keep FES as the internal name. Report any gap between the copy and the target build.

### FES promotion on X and YouTube

Codex and Claude Code automatically read and apply the relevant installed skills for FES promotion. Combine them when tasks overlap. Keep user reviews in Korean and public material in natural English for English-speaking players.

- Use `fes-video-production` for videos, with `youtube-script-writer` for scripts, `review-game-trailer` for gameplay edits and `remotion-render` for Remotion exports.
- Use `fes-promo-art` for promotional images and `thumbnail-concept` for YouTube thumbnails.
- Use `fes-english-devlog` for devlogs, posts, polls and scheduling, with `humanizer` for English editing and `content-repurposing` for channel adaptations.

Allow one X post every three days and up to two YouTube releases per week, one on Tuesday and one on Friday. Polls and Shorts count toward the relevant channel limit. Skip repetitive or insubstantial updates without catch-up posts. Exclude reply bots and automated replies.

#### Separate quality review before approval

After production and editing, review the exact final version before seeking publication approval. Report findings in Korean.

1. Run `no-ai-slop` in Detect mode on English copy, titles, captions and scripts. Keep the draft intact and flag specific lines. Separately rate directness, rhythm, respect for the reader, authenticity and information density from 1 to 10 each. Below 35/50 requires revision. This editorial score does not establish authorship or override a failed check.
2. For images, video or audio, apply `ai-media-quality-review` to the actual export in a fresh, empty review folder per run. Inspect composition, character continuity, UI text and mobile readability. For video check the opening, closing, transitions and playback. Listen to audio for cuts, pronunciation and sync. Investigate black frames and silence in context. A successful script alone cannot pass the review.
3. Compare claims, numbers and footage with the approved source and build. Check rights, spoilers and repetition. Mark each applicable check pass, fail or unverified with evidence. Hold failed or unverified items locally, fix only affected parts and recheck them and dependent outputs. Only a fully reviewed item may proceed to the user's explicit approval.

Prepare local drafts only until the user explicitly approves each final item, including its account, channel, copy, media, poll settings and timing with time zone. Approval is required before uploading, scheduling or publishing. Reconfirm changes. A calendar does not authorize publication.

### PC input (user decision, 2026-12-17)

Support both keyboard-only play and switching between keyboard and mouse within the same task. Verify each path separately, including visible focus, activation, cancellation and focus return. Record which screens and input methods were exercised.

### NPC merchant behavior and presentation (user decision, 2026-12-17)

- The backend owns merchant decisions and economic outcomes, including trades, capital accumulation, hiring, employees starting rival firms, expansion, competition for orders, mergers, bankruptcy and market effects.
- Design and integration specify which events players can observe, when, with what precision and through which data fields.
- The frontend presents disclosed events through news, profiles, maps, trade records, rankings and timelines. It must not invent missing economic events or independently simulate their outcomes.
- Keep simulated mock data clearly labeled and separate from production state. Mock runs do not verify engine behavior. For V21, document backend needs separately and focus UI work on progressive disclosure, immersion and controls. Leave the ongoing refactor untouched.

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
12. Except for discussion-only documents under section 4, Copilot must pass the applicable checks in section 4 before each commit batch and each push. Asset-only changes use the asset checks at both stages. Every push also requires the user's approval. No force-push or history rewrite.

**Correctness**
13. Before planning subsequent investigations, identify the economic structure and statistical definitions under study. Select observable quantities, units, periods and reconciliation identities. Exclude golden-hash comparisons and hash re-recording from the investigation. Previously recorded hash results are historical. For release CI, follow its separately maintained fixture procedure and reuse results for the same tree.
14. The simulation's rules and numbers change only when the plan says so. Scenario-only rules stay behind the scenario switch.
15. Behavior changes start from a failing focused test (or the plan records why that is impractical). Docs, formatting and mechanical edits are exempt.
16. Measure turn time for performance work or an explicit performance check. Use the same seed, workload and build profile for comparisons, and record elapsed time for analysis. Timing alone does not block progress. Check the simulation outcome separately.

During development, run the smallest check that exercises the changed behavior once. One agent owns each check. Wait for its exit status instead of repeatedly reading its log or launching another monitor. Re-run after a relevant fix or to answer a specific unresolved question. Reuse existing results for an unchanged tree. Reserve whole-suite, browser and long simulation runs for an affected path or the corresponding release gate. Use a design requirement or accounting invariant for each failure condition. Keep historical observations in analysis. Run the three-seed 30-year economy-flow calibration explicitly for balance work with cargo test --release -p fes-sim --test economy_health -- --ignored --nocapture.

**Safety**
17. The game makes no AI or network calls at runtime. Development tools may use the network the user set up, but no agent handles API keys or account secrets; the user creates them.

## 4. Copilot checks

**Discussion-only planning documents (standing exception).** When the staged change or the entire outgoing range consists only of planning drafts, design questions or handoff notes for discussion, skip Copilot, gates, tests and gate reports. No waiver is needed. Use [skip ci] for a dedicated discussion commit when appropriate. Every push still requires user approval. Changes to rules, executable files, configuration, assets or game data and mixed or uncertain scopes follow their applicable checks below.

**Asset-only commits and pushes (standing rule).** Before a commit, inspect the staged diff. Before a push, inspect every outgoing commit relative to the remote tip or the verified branch point for a new branch. Include deletions and both sides of renames. Ignore unrelated unstaged work. If any commit in the range contains other changes or the scope cannot be verified, use the normal checks below.

- Eligible changes include images, audio, models, animations, fonts and their own metadata, crop maps, production records, review notes and standalone previews. An isolated NPC gallery with its HTML, JS and CSV qualifies. Verify how each file is used. Game or shared tool code, gameplay data, runtime integration, settings, dependencies and CI changes use the normal checks even inside an asset folder.
- Run only the asset checks. Check scope, prohibited files, actual file sizes, commit trailers and Git LFS pointers and objects where applicable. Verify that the affected assets open, meet their format and content requirements and have valid references. Check affected crops, counts and preview behavior when relevant. Check for broken references after moves or removals. Reuse results for unchanged files and dependencies.
- Record the range, evidence and result in the usual report. A failed or missing required asset check blocks the operation. Mark the full gate as inapplicable under this rule. Skip Rust, WASM, web suites and builds, golden replay and benchmarks without a separate waiver. Push approval and release CI remain unchanged.

**Normal checks for other changes**

**Commit-batch check (fast)** — staged paths only; no forbidden files (rule 10) in the staged set or the commit range; trailers present (rule 11); `git status --short` clean of surprises. Unstaged changes under `Packages/` and `ProjectSettings/` are Unity update files the user keeps local on purpose: list them, never block on them.

**Pre-push gate (full)** — the commit-batch check, plus:
- in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo test --all-features`; `cargo check -p fes-sim --target wasm32-unknown-unknown` (needs that target installed); `bash scripts/check_file_length.sh`; the commands of rule 13.
- in `web/`: `npm run lint`; `npm run typecheck`; `npm test`; `npm run build`.
- the benchmark when the criteria in rule 16 apply.
- Results already recorded for the same commit and tree may be reused, not re-run.
