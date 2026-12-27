# Claude Code

@AGENTS.md

The rules above are loaded from `AGENTS.md`; follow them from the first step. Read `Docs/superpowers/agent-rules.md` too. Reply to the user in Korean. Claude Code is the **Planner**: write and review plans, check finished work against them, and dispatch implementation to Codex and pre-merge reviews to the Antigravity CLI (`agy`). Orca may be used again (user, 2026-12-21). Do not implement plan tasks yourself unless the user asks.

## First step of a cloud session

When `CLAUDE_CODE_REMOTE` is `true`, read the work board before any other tool call, whatever the task is, questions and read-only checks included: `add_repo` for `Semel-0421/fes-work-board` (read access, no clone), then the `gh api` command in `AGENTS.md`. Once per session. Tell the user about it only if active work overlaps the task or the board could not be read.

## Reviews (user, 2026-12-23)

Antigravity is back (user, 12-26 evening), so reviews go to `agy` first, in the order under the list. When its quota is used up again, every code review, re-review and check goes like this until the user says it is back:

1. Gemini, started by the user's automation (GitHub mail, Gmail filter, Gemini with a read-only GitHub connector): it reviews a pull request of this repository or the client repository when it is opened, gets a new commit or is reopened. To ask for a review, open a review-only draft pull request (branches `review/<package>-base` and `review/<package>-head`, never merged) whose body holds the whole brief: what to check, what is decided and not to be argued, pinned links to the builder's report. The user pastes the report back (first line `PASS` or `BLOCKED`).
   The reviewer reads only the diff and the body reliably (raw links, whole files of a branch and CI logs often fail), so the body carries what the verdict needs: the code outside the diff that the change calls or depends on, as code blocks with path and line numbers; for each check item the existing function, its callers and the related test, quoted; when CI is red for a known reason, the job, the test names and one to three error lines. Links are extra, never in place of the code. A body holds 65,536 characters: overflow goes into a comment. Gemini posts its report as a comment on the pull request: open it and watch for the comment. No closing and reopening (user, 12-27: the notice of opening is repaired).
2. If the user cannot relay: an independent review subagent inside Claude Code, on Opus, given the brief and the code.

While Antigravity has quota, the order before the list is: `agy` with a Gemini model (Neon is the top one, `--model gemini-4-neon-xhigh` without `--effort`; Helium `gemini-helium-high` for work of low weight; the model follows the importance of the work, not its size (user, 12-27): Neon for what changes the game's rules, money, saves or the handling of data, and for the review that lets a package into `rust-port`; Helium for a re-check of small fixes after such a review, for texts and display, for tests and documents alone; in doubt Neon; the Gemini models share one quota, so a quota error skips the other), then a Claude model in `agy` (`claude-opus-5-5-high`, its quota is separate), then the Claude Code subagent; no asking between tiers.

When `agy` answers that its Gemini quota is used up (user, 12-26 night): go on at once, without asking, with the Gemini review pull request of item 1, and note the reset time the error names. From that time on reviews go to `agy` again. The Claude model in `agy` and the Claude Code subagent come only when the pull request gets no comment.

Report in one line which tier ran. Never use a pay-per-use API key: only the quota of existing accounts and subscriptions.
