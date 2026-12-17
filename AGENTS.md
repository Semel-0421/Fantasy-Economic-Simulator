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
4. For asset-only commits and pushes, Copilot runs only the asset checks in §4. Other changes use the fast commit check and full pre-push gate. Copilot records the push result in `.superpowers/sdd/<plan>/gate-report.md`.
5. A push happens only after Copilot's pass **and** the user's yes.

## Key rules (see the full file)

- **Everything delivered to the user is in Korean.** Code, commits and agent-to-agent files are in English.
- Codex uses gpt-6.1-sol where possible and gpt-6-astra only for deep reasoning; model and reasoning effort may be changed per task without asking the user.
- Token efficiency for every agent, Claude included: the cheapest model and lowest effort that do the task well; raise only when needed.
- Near a usage limit, an agent writes `handover.md` and an agent with quota left continues the work (see the rules file).
- Only the user approves pushes, account work and scope expansion.
- Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB, secrets; never `git add -A`.
- Free mode must match the recorded fixtures (`fes-golden check`, as in `.github/workflows/engine.yml`); a plan that changes rules or data says when to re-record.
- No in-game AI or network calls; no agent handles API keys or account secrets.
