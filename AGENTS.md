# Agent roles

Three AI agents work on this project, each in one role. Since 2026-12-17 (user rule) Orca and GitHub Copilot are not used until the user says otherwise; agents are started directly.
**The full shared rules are in `Docs/superpowers/agent-rules.md` (Korean: `agent-rules.ko.md`). Every agent reads and follows them.**

| Role | Agent | Does | Does not |
|---|---|---|---|
| Planner, final reviewer, backend builder | Claude Code | Writes and reviews plans and specs; checks finished work against them; settles design, determinism and fixture questions; hands out tasks with model and effort; builds the plan tasks of `engine/` and its fixtures (sessions on Opus or cheaper) | Build client tasks, except those a plan names for it |
| Frontend builder | Codex | Executes the plan tasks of the native client (the shell and the screens of `Tools/v44/`): code, tests, gates, one commit per task, a report per task; reviews what Claude built | Change a plan's scope; push; build engine tasks, except those a plan names for it |
| Pre-push reviewer | Antigravity CLI (`agy`) | Reviews every outgoing commit read-only before a push, against the plan and the recorded §4 results; reports pass or numbered blockers | Edit code, run builds, or push |

## Flow

1. Claude writes the plan (with a Korean `.ko.md` copy for the user) and briefs the builder, choosing model and effort for the task.
2. The builder implements, runs the §4 checks, commits locally, and writes `.superpowers/sdd/<plan>/task-N-report.md` with the check output. Engine work is built by Claude sessions or subagents, client work by Codex; the other side only where a plan names it or the user asks (rules file, section 2).
3. The side that did not build checks the report against the plan (Codex for engine work, Claude for client work); gaps go back to the builder.
4. Before a push, Antigravity reviews the outgoing range (`agy -p "<brief>" --mode plan --effort high`, run from the checkout, read-only, output saved to `.superpowers/sdd/<plan>/gate-report.md`). Asset-only pushes are reviewed against the asset checks in §4. Consultation documents (plans, specs and research notes still under discussion) skip this review; code never does.
5. A push happens only after Antigravity's pass **and** the user's yes.

## Key rules (see the full file)

- **Everything delivered to the user is in Korean.** Code, commits and agent-to-agent files are in English.
- Codex uses the newest Sol model where possible (gpt-6.2-sol on 2026-12-20) and the newest Astra (gpt-6.3-astra) only for deep reasoning; model and reasoning effort may be changed per task without asking the user.
- Token efficiency for every agent, Claude included: the cheapest model and lowest effort that do the task well; raise only when needed.
- Near a usage limit, an agent writes `handover.md` and an agent with quota left continues the work (see the rules file).
- Only the user approves pushes, account work and scope expansion.
- Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output, files over 5 MB, secrets; never `git add -A`.
- Free mode must match the recorded fixtures (`fes-golden check`, as in `.github/workflows/engine.yml`); a plan that changes rules or data says when to re-record.
- No in-game AI or network calls; no agent handles API keys or account secrets.
- WebAssembly builds and GitHub Pages deployments have stopped. Preserve the last Pages deployment. See [delivery](Docs/superpowers/delivery.md). Run benchmarks only when explicitly requested by the user (rule 16).
- How the engine tests are laid out, run and extended: [tests](Docs/superpowers/testing.md).
