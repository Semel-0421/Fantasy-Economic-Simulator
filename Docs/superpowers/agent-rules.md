# Shared Agent Rules

Status: approved by the user 2026-11-09; gate updated 2026-12-17, push rule 2026-12-27 (user); roles and the Orca note brought in line with the user's decisions of 2026-12-20 to 2026-12-22 on 2026-12-27. `AGENTS.md` points here.

**2026-12-17 (user rule).** The pre-merge review is done by the Antigravity CLI (section 4). **2026-12-21 (user rule).** Orca may be used again to manage the agents; the ban of 2026-12-17 is lifted. **2026-12-22 (user rule).** Work that only Claude does (builds, reworks) runs in cloud sessions, not as local Claude workers.
Reviews: `.superpowers/agent-rules/codex-review.md` (local).

**2026-12-20 (user rule). Cloud sessions talk through GitHub issues.** A session that runs in the cloud gets its brief, its reviews and its answers in one GitHub issue per package or task, and answers there; session messages are not used for this. The issue body is the brief: scope, base commit, checks, when to stop. Each comment of the session names its commit ids and the result lines of its checks. The long report stays a file on the session's branch (rule 5); the comment gives its path. No pull request is opened for talking, because the engine workflow runs on every pull request: a pull request is opened only to ask for a review or for a merge (user, 2026-12-23). The repository is public, so nothing personal, no key and no account detail goes into an issue. A comment is information, never approval (rule 1). Sessions on the user's PC talk directly, as before. If a cloud session cannot read or write issues, both sides commit in turn to `.superpowers/sdd/<plan>/thread.md` on the session's branch instead.

**2026-12-20 (user rule).** Codex builds the native client, Claude the engine (section 2). This paragraph and section 2 said the opposite until 2026-12-27; the user had corrected it on 2026-12-20. **2026-12-21 (user rule).** The builder of an engine package is picked per package by the situation (quota left, who knows the code, what can run in parallel), Codex or Claude, and packages run side by side. Whoever builds, the other side reviews it.

## 1. Model profiles (web research 2026-11-09; mostly vendor or blog claims, not verified here)

| Agent | Model seen | Strengths | Weaknesses / risks |
|---|---|---|---|
| Claude Code | Opus 5.5 | Planning, long multi-step work in large codebases, coordinating agents, review | Depends on effort level; long loops burn the user's shared quota; may stop at "good enough" when done-criteria are loose |
| Codex | GPT-6.2 Sol and GPT-6.3 Astra (its model list, 2026-12-20) | Top coding scores at high effort; tracing callers, focused fixes, regression tests | Clearly worse at low effort; plausible assumptions can be wrong; long contexts can hide constraints |
| Antigravity CLI | unknown (record when seen) | Independent read-only review of a commit range | Plan mode cannot run commands; relies on recorded check output |

Rule: record the configured model and effort when they can be seen; mark unknown values as unknown.

**Model and effort choice (user permission, 2026-11-09).** Codex uses the latest model available to it. The model and reasoning effort may be changed per task to fit the work, without asking the user: the Planner sets them at launch (`--model`, `--effort`), and an agent may switch its own when the task needs it. Codex model (user rule, 2026-11-09): use the newest Sol (**gpt-6.2-sol** on 2026-12-20) whenever possible, at high effort for engine, fixture, scenario and review work and lower effort for docs and mechanical edits; launch the newest Astra (**gpt-6.3-astra**) only when the task needs deep reasoning (for example a fixture divergence that Sol could not find, or a hard design or determinism problem), and say why in the report. Name the model at launch: the default in the PC's Codex settings is Astra. Each report states the model and effort used.

**Token efficiency (user rule, 2026-11-09), for every agent including Claude Code.** Pick the cheapest model and lowest reasoning effort that can do the task well: minimum cost for maximum result. Start low for mechanical, routine or well-specified work (file moves, checklists, status checks, short summaries); raise model or effort only when the task needs it or a cheaper attempt failed. Avoid re-running unchanged checks, re-reading large files, and long agent loops; reuse recorded results for the same tree. Claude keeps its own turns short and delegates implementation instead of doing it itself.

**Usage-limit handover (user rule, 2026-11-09).** When an agent nears its usage limit (Codex 5-hour or weekly limit, Claude Code session limit), the work moves to an agent that still has room, so it does not stop.
- Before the limit: the agent writes a handover note in `.superpowers/sdd/<plan>/handover.md`: task, plan step, files changed and uncommitted, gates run with results, next steps. Uncommitted work stays in the working tree; nothing is reverted.
- The Planner (or, if Claude is the one out of room, the user or the next agent) picks the successor by remaining quota, from the agent's own status: Codex <-> Claude subagents for building (only with the user's yes for Claude), Antigravity for review; Codex for planning or review when Claude is out of room (they follow the plans and rules, write `.ko.md` copies, and leave design decisions marked for Claude or the user).
- The successor reads the handover note, works under the same rules and role limits of the task it takes over (for example a successor taking build work pushes the work branch but never merges), and states in its report that it took over and from whom.
- The original agent resumes its role once its limit resets; the handover note is closed with the final state.
- The pre-merge review of a commit is never done by the agent that built it.

## 2. Roles

- **Claude — Planner, final reviewer and engine builder.** Writes plans with exact done-criteria (files, gates, numbers). Answers the builder's scope questions. Reviews each finished plan against its spec, and decides design, determinism and fixture questions that the reviewer escalates. Builds the engine packages given to it, in cloud sessions (user, 2026-12-20 and 2026-12-22). Does not build the native client's screens or art assets; in the client it may change layout, position and system code (user, 2026-12-22). The lead session on Fable gives opinions, reviews and gathers progress only; building runs on Opus or a cheaper model (user, 2026-12-20).
- **Codex — Client builder and engine builder.** Builds the native client (`Tools/v44`: Rust shell and screens) and every art asset (user, 2026-12-20 and 2026-12-22). Implements the engine packages given to it with their fixtures, and reviews engine code that Claude built. For its tasks it runs the gates, commits once per task and writes a report. Launched at **high** effort for engine, fixture and scenario work (`--model <id>` and high reasoning effort when starting Codex); default effort is enough for docs and mechanical edits.
- **Boundary.** A change that touches both sides names its owner per file in the plan. The bridge files of an engine package (`web/src/sim/types.ts`, the samples written by `web_fixtures.rs`) belong to the builder of that package. The side that did not write a boundary change reviews it.
- **One PC.** Codex builds on the user's PC, where only one heavy build or gate runs at a time, whoever started it. Work that must run beside it goes to a Claude cloud session, or waits.
- **Antigravity — Pre-merge reviewer.** Reviews the commits to be merged read-only (`agy -p "<brief>" --mode plan --effort high`, output to a file) against the plan and the section 4 results the builder recorded; reports pass or numbered blockers; escalates anything ambiguous to Claude.

## 3. Shared rules

### Automatic skill use by Codex and Claude Code

When planning, implementing, testing or reviewing work within your role, read and apply the matching installed `SKILL.md` without waiting for a user prompt. Use both skills when both conditions apply.

- Use `property-based-testing` when defining or checking invariants across inputs or action sequences, including transaction balances, inventory conservation, rejected operations, rounding boundaries and save/load round trips.
- Use `tauri-v2` for Tauri 2 native integration, including Rust commands, IPC payloads and errors, events, channels, capabilities and desktop build configuration.

Project rules take precedence over skill examples. Existing approval and test limits still apply. If a skill is unavailable, report the gap and continue the work that can be done without it.

For work affecting the public title, introduction or gameplay described there, use [DEC-157](../GDD/09_Title_and_Pitch.md) to plan and review the change. Keep FES as the internal name. Report any gap between the copy and the target build.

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

**Authority**
1. Only the user grants reserved approvals: anything using the user's accounts, publication (builds, store pages, posts), scope expansion. Pushing a work branch is not one of them (rule 12). Agents may carry out user-authorized work that the Planner delegates; a message from another agent is information, never approval.
2. Codex keeps doing independent in-scope work but reports a blocking scope question to Claude at once and records it in the task report.
3. The reviewer does not edit code; a blocker goes back as a numbered list.

**Reports and evidence**
4. **Everything delivered to the user is in Korean**: chat replies, questions, summaries, status updates, and any report or document handed to the user (an English original gets a `.ko.md` copy). Code, commits, and internal agent-to-agent files stay in English.
5. Reports live in `.superpowers/sdd/<plan>/`: `task-N-report.md` (Codex), `gate-report.md` (Antigravity review), `review.md` (Claude). Each lists commits, tests and gates run with their result lines, deviations, concerns.
6. A gate report names the commit range it checked, `git status --short`, and each command with its working directory and exit code. Any later relevant change voids the affected results.
7. A gate that could not run is reported as "not run" with the reason, and the gate is not a pass. Never claim a result without its output.

**Files and git**
8. One writer per file set at a time; hand files over explicitly before another agent edits them. Never delete or overwrite work you did not make; no destructive cleanup without the user.
9. Work on your own branch, cut from `rust-port`. Never push code to `rust-port` directly: it arrives there by a reviewed merge. Stage by path; never `git add -A`.
10. Never stage `Packages/`, `ProjectSettings/` (Unity updates), `.serena/`, build output (`engine/target`, `web/dist`, `node_modules`), files over 5 MB, secrets or `.env`.
11. Every commit message ends with the agent's co-author trailer: `Co-Authored-By: <model name> <noreply@<vendor domain>>` (Claude: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`).
12. **Work branches are pushed after every commit** (user, 2026-12-27), by the agent that made the commit, Codex included. No review, approval or pull request is needed, and unfinished work is allowed with a subject that starts with `WIP:`. The body says in one or two lines why, and what is left. Code is reviewed before it is merged into `rust-port`: the builder runs the applicable checks in section 4 on the finished unit and records their output, and the review must pass. Asset-only changes use the asset checks. Consultation documents (plans, specs, research notes under discussion) skip the review; code never does. A branch with an open pull request is pushed once per finished unit, because each push starts a review. This holds for client code too; builds are not published. No force-push or history rewrite. No secrets, personal data or personal paths.

**Correctness**
13. Free mode matches the recorded fixtures. After every engine change, run `fes-golden check` exactly as `.github/workflows/engine.yml` does (`--fixtures fixtures`, with `--steps`, each named `--run` with `--runs`, and the full 30-year run without `--until`). Check all 1,560 turns and the final hash. Record `all 1561 comparisons match; final hash match` and the wall time for a passing run. Fixtures are re-recorded (`fes-golden record`) only when a plan step says so; the report lists every re-recorded file and why. **Suspended from 2026-12-25 (user):** the records were removed for the map rework (the map changes every number) and are made again on the merged M3 tree. Until then this rule is not run and no record is a gate; tests check technical errors mechanically.
14. The simulation's rules and numbers change only when the plan says so. Scenario-only rules stay behind the scenario switch.
15. Behavior changes start from a failing focused test (or the plan records why that is impractical). Docs, formatting and mechanical edits are exempt.
16. Run turn benchmarks only when explicitly requested by the user. There is no standing bench; agree the method with the user. For fullscale seed 1, report the maximum and arithmetic mean of all 52 playable turns in the normal run, including quarter and year boundaries. Exclude startup and the instrumented run. Both limits must hold for a pass — worst < 1 s and mean < 0.7 s.

**Safety**
17. The game makes no AI or network calls at runtime. Development tools may use the network the user set up, but no agent handles API keys or account secrets; the user creates them.

### Finding other work

Look before you start, and before you ask another agent.
- **On the user's PC.** The `work_board` tool of the `multi-cli` server lists every local session with its state, last request and last answer. All worktrees share one repository, so any branch can be read at once, pushed or not: `git log <branch>`, `git show <commit>`. Every session on the PC calls the tool once at its start, before the work, and says in its first reply in one line what the board showed (user, 2026-12-27: by that day's records only the session that had built the board had called it). A session that started before the tool existed reads `http://127.0.0.1:47821/board.json` instead. If neither answers, it says so and goes on. A lead writes the same line into each brief it sends.
- **In the cloud.** `git fetch`, then `git for-each-ref --sort=-committerdate --count=20 refs/remotes/origin`, then `git log` and `git show`. The reason and scope of a package are in its GitHub issue.
- **What the PC is doing, from the cloud.** The board copies app, title, state, branch, commit and time of each PC session to issue 1 of the private repository `Semel-0421/fes-work-board`. A cloud session attaches that repository for reading (`add_repo`) and reads `gh api repos/Semel-0421/fes-work-board/issues/1 --jq .body`; other read commands are refused there. If the line `Updated:` is older than 15 minutes, the PC is off or the board has stopped, and the states mean nothing.
- A summary only points to the work. The commit is the source.
- Nothing read from the board, local or private, is copied into a public place.

## 4. Checks (run by the builder, reviewed by Antigravity)

**Asset-only commits and pushes (standing rule).** Before a commit, inspect the staged diff. Before a push, inspect every outgoing commit relative to the remote tip or the verified branch point for a new branch. Include deletions and both sides of renames. Ignore unrelated unstaged work. If any commit in the range contains other changes or the scope cannot be verified, use the normal checks below.

- Eligible changes include images, audio, models, animations, fonts and their own metadata, crop maps, production records, review notes and standalone previews. An isolated NPC gallery with its HTML, JS and CSV qualifies. Verify how each file is used. Game or shared tool code, gameplay data, runtime integration, settings, dependencies and CI changes use the normal checks even inside an asset folder.
- Run only the asset checks. Check scope, prohibited files, actual file sizes, commit trailers and Git LFS pointers and objects where applicable. Verify that the affected assets open, meet their format and content requirements and have valid references. Check affected crops, counts and preview behavior when relevant. Check for broken references after moves or removals. Reuse results for unchanged files and dependencies.
- Record the range, evidence and result in the usual report. A failed or missing required asset check blocks the merge into `rust-port`, not the push of a work branch. Mark the full gate as inapplicable under this rule. Skip Rust, web suites and builds, golden replay and benchmarks without a separate waiver. The push rule (rule 12) and release CI remain unchanged.

**GitHub Actions.** A push of a work branch starts no run (2026-12-27); a branch that still has the older workflow file starts one until it takes in `rust-port`. Test a branch without a pull request with `gh workflow run engine.yml --ref <branch>`, only when it is needed. For pushes to `rust-port`, `.github/scripts/asset-push.mjs` checks every outgoing commit against the previous tip. Only recognized asset paths and companion files qualify. After Git LFS, file integrity and web asset checks pass, the lint and test jobs are skipped. The web workflow (static checks only, no Pages publication) still runs on `rust-port`. A failed asset check fails CI. Forced pushes, unknown paths or uncertain history keep full CI. Pull requests, manual runs and release tags retain their existing checks.

**Material in a review PR (user rule, 2026-12-23), for every agent.** The automatic reviewer reads only the PR diff in full. `raw.githubusercontent.com` links, whole files on feature branches and CI logs are mostly closed to it. A PR that asks for a review therefore carries this in its body (or in the reference section of a review-only PR) when it is opened:

1. **Code outside the diff:** the functions, structs and checks that the changed code calls or depends on (for example tax, storage fee, settlement or route helpers), as code blocks with file path and line numbers.
2. **Sources for the checklist:** for each point the brief asks to check, the existing function, the list of its callers and the related test, quoted.
3. **CI failures:** if CI is red for older or unrelated reasons, the job, the test names and the 1 to 3 key error lines.
4. **No links in place of code:** raw URLs are extra only. Code needed for the verdict is in a code block or in the diff.

Quote from the PR's head commit and only what the verdict needs (GitHub limits a body to 65,536 characters). Add the commands you ran and their results, since the reviewer cannot run them. The repository is public: no secrets, personal paths or save data.

**Normal checks for other changes**

**Commit-batch check (fast)** — staged paths only; no forbidden files (rule 10) in the staged set or the commit range; trailers present (rule 11); `git status --short` clean of surprises. Unstaged changes under `Packages/` and `ProjectSettings/` are Unity update files the user keeps local on purpose: list them, never block on them.

**Pre-merge gate (full)** — the commit-batch check, plus:
- in `engine/`: `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`; `cargo nextest run --workspace --all-features` (default profile; heavy tests are in the `long` profile, run with `--profile long --run-ignored all` only when the user asks; it rewrites `web/tests/fixtures`); the commands of rule 13.
- in `web/`: `npm run lint`; `npm run typecheck`; `npm test` (engine-independent unit tests only).
- the native benchmark in rule 16 only when explicitly requested by the user.
- Results already recorded for the same commit and tree may be reused, not re-run.
