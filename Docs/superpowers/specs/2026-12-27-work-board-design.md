# Work board and open pushes: design

Status: approved by the user (2026-12-27), private status board included. Korean copy: `2026-12-27-work-board-design.ko.md`.

## Intent

Claude, Codex, Antigravity and Orca sessions on the PC, and Claude cloud sessions, should be able to see what the others are doing without the user carrying messages. The existing hub (`multi-cli`) stays empty because agents must write to it by hand, and it has no screen.

User decisions (2026-12-27):

- The board shows summaries only. Full detail is looked up in git by whoever needs it.
- GitHub is the main place to look. Push conditions are relaxed so that work is found easily, cloud sessions included.
- PC session state is also published to a private repository, so that cloud sessions know which work is active.
- Client source code may be public (a Linux version is planned later). So it follows the same push rule as everything else, and no guard is built. Builds are still not published.

Non-goals: sending messages or orders, showing whole conversations, live state of cloud sessions, a history of past states.
Anti-goals: agents having to report by hand; secrets or personal data reaching the public repository; extra review or CI cost.

## Facts checked (2026-12-27)

- `pr-review` and the review bot react to pull requests only. `engine` ran on every branch push as well; Part 1 changes that.
- The agent rules require a review and the user's yes before every push, and forbid Codex to push. The user already dropped the yes on 2026-12-22, but the files were not changed.
- `codex/v44-m3-fit` and `codex/v44-m3-design` have 70 and 75 unpushed commits with the newest native client (`Tools/v44/`). A search of them found no key, mail address or personal path. Cloud sessions cannot see this work until it is pushed.
- `git status` took up to 7 s per folder, so it cannot run every 2 s.

## Approaches

| Approach | Trade-off |
|---|---|
| **A. Read what the apps and git already record; relax pushes (chosen)** | Nobody has to report. Readers depend on app formats that may change. |
| B. Agents report to a shared board or a GitHub issue | Works from anywhere, but the current hub shows that nobody keeps it up. An automatic issue would also publish session titles. |
| C. Push automatically on every commit | Nothing is forgotten, but one bad commit is public at once. |

## Part 1: push rules

1. **Work branches.** Every agent, Codex included, pushes its own work branch after each commit. No review, no approval, no pull request. Half-finished work is allowed; the commit subject then starts with `WIP:`.
2. **Commit body.** One or two lines: why, and what is left. This is what makes a search useful.
3. **Unchanged.** Code is reviewed before it is merged into `rust-port`. A branch with an open pull request is pushed once per finished unit, because each push spends the Gemini quota. A builder therefore works on its work branch and moves the `review/*` branch only when a unit is ready. No force-push. No secrets, personal data or personal paths.
4. **CI.** `engine.yml` ran the full checks (about 30 minutes) on every branch push. It now runs on pull requests, on pushes to `rust-port` and on demand, so pushing often costs nothing.
5. Files to change: `.github/workflows/engine.yml`, `delivery.md`, `testing.md`, `AGENTS.md`, `CLAUDE.md`, `Docs/superpowers/agent-rules.md` and its Korean copy.

First use: push the existing unpushed branches after a check of each range for secrets and personal data. The two client branches are included.

## Part 2: looking things up

- **On the PC:** all worktrees share one repository, so any branch is readable at once, pushed or not.
- **In the cloud:** `git fetch`, then `git for-each-ref --sort=-committerdate --count=20 refs/remotes/origin`, then `git log` and `git show`. The reason and scope of a package are in its GitHub issue, as today. This recipe goes into `agent-rules.md`.

## Part 3: the board

An extension of the existing `multi-cli-mcp` program: Python standard library, no new packages.

- **Collector.** Reads, never writes, app records:

| Source | Read from |
|---|---|
| Claude | live session files (title, folder, busy or idle); a session whose process is gone is dropped |
| Codex | thread and turn databases; subagent threads are folded into their parent |
| Antigravity | conversation summaries of the desktop app, the CLI and WSL |
| Orca | `orca worktree ps --json`, for agents not already found above (Cursor) |
| git | branch, last commit, unpushed count, uncommitted file names, pull request |
| GitHub | branches moved in the last 48 h that no local session has checked out, open pull requests, recent issues |

- **Refresh.** App state every 2 s; git, Orca and WSL every 30 s (each needs a program to be started; Orca alone takes 3.6 s); `git fetch` and GitHub every 2 min. WSL is read only while it is already running. The page and the tool read one stored snapshot.
- **Page.** Served on `127.0.0.1` only and opened from a desktop icon in its own window. It answers only requests whose Host is the local address, and escapes all text. Cards are sorted: working, waiting, idle, GitHub. A card opens to the last request and last answer, the branch and commit, changed files, and the location of the conversation record.
- **Warnings.** Two sessions working in one folder; commits not pushed for over an hour.
- **Tool.** `work_board` in the hub: the same snapshot as compact JSON, with repository, branch and commit so the reader can go to git. If the board is not running, the tool collects once by itself.
- **Failure.** Each source fails alone: its cards are marked "cannot read" with the time of the last good read, never shown as idle.
- Requests, answers and conversation records stay on the PC. The program publishes only what Part 4 lists.

## Part 4: private status board

- **Place.** A new private repository used for nothing else (`fes-work-board`). One issue; its body is overwritten.
- **Published.** App, session title, working or idle, branch, last commit id, time of the update. Built from this fixed list of fields, never by removing fields from the full snapshot.
- **Never published.** Requests, answers, file names, paths, conversation records.
- **When.** Only when the state changed, at most once every 2 min; otherwise the time alone every 10 min. A reader treats a body older than 15 min as "PC off or board stopped".
- **Safety.** Before each write the program checks that the repository is private, and stops publishing if it is not. A failed write is shown on the page and does not stop the board.
- **Rule for agents.** Nothing read from the status board is copied into a public commit, issue or pull request. This goes into `agent-rules.md`.
- **Reading it from the cloud** (tried on 2026-12-27). A cloud session attaches the repository with its `add_repo` tool (read access), then reads `gh api repos/Semel-0421/fes-work-board/issues/1`. The GitHub issue tool and `gh issue view` did not work. Whether each new session must attach it again is not known; the recipe assumes so.

## Checks

- Collector: small fixtures per source, including a broken record and a dead process.
- Status board: the published body holds only the listed fields, also when a title or a request contains a path; nothing is written when the repository is not private.
- By hand: start and end one turn in Claude, Codex and Antigravity and see the card change within 5 s. Push one work branch and see that no CI run and no review request starts.

## Risks

- App updates can change a record format; that source then shows "cannot read".
- Antigravity live updates are not proven yet; four of its CLI records say "running" and may be stale. If so, a record not touched for 10 min is shown as "unclear".
- Work branches are public the moment they are pushed, and cannot be taken back for certain.

## Left to the builder

Port, file layout inside `multi-cli-mcp`, page styling, how the page is started at login. Order: rules, first pushes, board, private status board.
