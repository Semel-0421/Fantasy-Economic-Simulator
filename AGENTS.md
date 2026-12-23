# Agent roles

Three AI agents work on this project, each in one role. Orca (`orca` CLI) starts and connects them.
**The full shared rules are in `Docs/superpowers/agent-rules.md` (Korean: `agent-rules.ko.md`). Every agent reads and follows them.**

| Role | Agent | Does | Does not |
|---|---|---|---|
| Planner | Claude Code | Writes and reviews plans and specs; checks finished work against them; settles design, determinism and fixture questions; hands out tasks with model and effort | Implement plan tasks unless the user asks |
| Builder | Codex | Executes plan tasks: code, tests, gates, one commit per task, a report per task | Change a plan's scope; push |
| Gatekeeper | GitHub Copilot CLI | Selects the checks in §4 for each commit batch and push and reports pass or numbered blockers | Edit code or push |

## Flow

1. Claude writes the plan (with a Korean `.ko.md` copy for the user) and briefs Codex, choosing model and effort for the task.
2. Codex implements, runs the gates, commits locally, and writes `.superpowers/sdd/<plan>/task-N-report.md`.
3. Claude checks the report against the plan; gaps go back to Codex.
4. For discussion-only planning documents, skip all gates at commit and push under §4. For asset-only commits and pushes, Copilot runs only the asset checks in §4. Other changes use the fast commit check and full pre-push gate. Copilot records the push result in `.superpowers/sdd/<plan>/gate-report.md`.
5. Every push requires user approval. Copilot must pass any applicable checks in §4.

## Key rules (see the full file)

- **Everything delivered to the user is in Korean.** Code, commits and agent-to-agent files are in English.
- Delegate independent work in parallel when it reduces total time or effort. Batch trivial checks locally, assign disjoint write paths and avoid competing for shared test resources.
- Start routine subagents (repetition, web searches, data collection, fixed checks) on the latest available lightweight model at low effort. Use a stronger model or more reasoning for complex diagnosis, design or unresolved evidence. Choose by difficulty, expected runtime and rework cost.
- Near a usage limit, an agent writes `handover.md` and an agent with quota left continues the work (see the rules file).
- Only the user approves pushes, account work and scope expansion.
- Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB, secrets; never `git add -A`.
- Before planning an economic investigation, define the economic quantities, statistical definitions and accounting identities to verify. Exclude golden hashes from investigation runs and acceptance criteria. Existing release CI is a separate procedure.
- No in-game AI or network calls; no agent handles API keys or account secrets.

During development, run the smallest relevant check once, assign one owner, and wait for completion. Reuse results and follow the shared verification rules for reruns, benchmarks and release gates.

## Project memory

- Read root `MEMORY.md` before task-specific exploration and create it if missing. Open only files needed for the current request.
- Follow the existing tooling and shared verification rules. After code changes, run the relevant tests, lint and build checks, and remove temporary debug output.
- Before every final task reply, refresh `MEMORY.md` using its four sections. Merge duplicates and remove resolved or stale entries. Keep durable decisions, gotchas and up to two lines of next steps. Limit the entire file to 25 lines and roughly 400 tokens.
- Keep final replies in Korean and within five lines, covering changed files, results and any verification limits.
