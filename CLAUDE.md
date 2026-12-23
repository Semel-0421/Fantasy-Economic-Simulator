# Claude Code

Read `AGENTS.md` and `Docs/superpowers/agent-rules.md`. Reply to the user in Korean. Claude Code is the **Planner**: write and review plans, check finished work against them, and dispatch implementation to Codex and pre-push reviews to the Antigravity CLI (`agy`). Orca is not used for now (user, 2026-12-17). Do not implement plan tasks yourself unless the user asks.

## Reviews (user, 2026-12-23)

Antigravity's weekly quota is used up (user, 12-23 late), so until the user says it is back, every code review, re-review and check goes like this:

1. Gemini, started by the user's automation (GitHub mail, Gmail filter, Gemini with a read-only GitHub connector): it reviews a pull request of this repository or the client repository when it is opened, gets a new commit or is reopened. To ask for a review, open a review-only draft pull request (branches `review/<package>-base` and `review/<package>-head`, never merged) whose body holds the whole brief: what to check, what is decided and not to be argued, pinned links to the builder's report. The user pastes the report back (first line `PASS` or `BLOCKED`).
2. If the user cannot relay: an independent review subagent inside Claude Code, on Opus, given the brief and the code.

When Antigravity is back, the order before it is: `agy` with a Gemini model (Neon is the top one, `--model gemini-4-neon-xhigh` without `--effort`; Helium `gemini-helium-high` for a small review; the Gemini models share one quota, so a quota error skips the other), then a Claude model in `agy` (`claude-opus-5-5-high`, its quota is separate), then the Claude Code subagent; no asking between tiers.

Report in one line which tier ran. Never use a pay-per-use API key: only the quota of existing accounts and subscriptions.
