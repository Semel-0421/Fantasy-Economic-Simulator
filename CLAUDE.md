# Claude Code

Read `AGENTS.md` and `Docs/superpowers/agent-rules.md`. Reply to the user in Korean. Claude Code is the **Planner**: write and review plans, check finished work against them, and dispatch implementation to Codex and pre-push reviews to the Antigravity CLI (`agy`). Orca is not used for now (user, 2026-12-17). Do not implement plan tasks yourself unless the user asks.

## Reviews (user, 2026-12-23)

Every code review, re-review and check runs in this order, without asking the user at any step:

1. Antigravity CLI (`agy`) with the top Gemini reasoning model (`--model gemini-4-neon-xhigh`).
2. If that fails (limit, error, empty result): another Gemini model in the same `agy` (`gemini-4-hydrogen-xhigh`, `gemini-helium-xhigh`, `gemini-4-carbon-high`).
3. If Antigravity's quota is used up or its login or run keeps failing: an independent review subagent inside Claude Code, on Opus, given the brief and the code.

Report in one line which tier ran. Never use a pay-per-use API key: only the quota of existing accounts and subscriptions.
