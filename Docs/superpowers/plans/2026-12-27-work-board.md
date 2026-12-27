# Work Board and Open Pushes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Agents push work branches freely, and one local board shows every session's state, with an optional private copy for cloud sessions.

**Architecture:** A shared `pre-push` hook keeps client code off the public repository; then the rules are relaxed. `multi-cli-mcp` gains a collector that reads app records and git into one snapshot file; a small local web page and the `work_board` tool both read that file. A publisher writes a reduced copy to one issue of a private repository.

**Tech Stack:** POSIX sh (hook), Python 3.10+ standard library, plain HTML/JS, `git`, `gh`, `orca`.

**Spec:** `Docs/superpowers/specs/2026-12-27-work-board-design.md`

## Global Constraints

- App records are opened read-only (`file:...?mode=ro` for SQLite). Never write to them.
- No new packages.
- The page is served on `127.0.0.1` only. Port 47821.
- Refresh: app state 2 s; git, Orca, WSL 30 s; `git fetch` and GitHub 120 s.
- WSL is read only while Ubuntu is already running.
- Published fields, and no others: app, title, state, branch, commit, time.
- A source that fails shows "cannot read" with its last good time, never "idle".
- Never call `os.kill(pid, 0)` on Windows: it ends the process.
- Every child process on Windows gets `creationflags=CREATE_NO_WINDOW`, a timeout and `GIT_TERMINAL_PROMPT=0`.
- Game repository: stage by path, no force-push, English commits with the agent's trailer.

## Review Focus

1. A session title that is really the user's request (Codex and Antigravity do this): it must not be published. Task 6.
2. A record left at "running" by a crashed app: shown as "unclear", not "working". Task 3.
3. A process id reused by another program: the dead Claude session disappears. Task 3.
4. A worktree folder deleted while its session is still listed: the card stays, without git data. Task 4.
5. A web page on the internet calling the local port: refused by the Host check. Task 5.

## Files

| Place | File | Purpose |
|---|---|---|
| game repo | `Tools/pre-push.sh` (new), `Tools/test-pre-push.sh` (new), `Tools/install-hooks.sh` | guard, its test, installer |
| game repo | `AGENTS.md`, `CLAUDE.md`, `Docs/superpowers/agent-rules.md`, `.ko.md` | rules |
| `D:\multi-cli-mcp` | `core/board_sources.py` (new) | Claude, Codex, Antigravity, Orca readers |
| | `core/board.py` (new) | git, GitHub, snapshot, warnings |
| | `core/board_server.py`, `web/board.html` (new) | refresh loop, page |
| | `core/board_publish.py` (new) | private copy |
| | `core/mcp_server.py`, `multi_cli_mcp.py`, `README.md`, `config/board.json` (new) | tool, commands, settings |
| | `tests/test_board.py` (new), `tests/test_multi_cli_mcp.py` | tests |

A **card** is a dict: `id, app, title, title_is_request: bool, state, cwd, updated_at: float, last_request, last_answer, record, helpers: int, git: dict | None`. `state` is one of `working, waiting, idle, unclear`. Text fields are cut to 2,000 characters.

---

### Task 1: Guard for client code

**Files:** `Tools/pre-push.sh`, `Tools/test-pre-push.sh`, `Tools/install-hooks.sh` on a new branch `claude/open-pushes` cut from `origin/rust-port`.

**Interfaces:** Produces the hook contract of git: arguments `<remote name> <url>`, ref lines on stdin, exit 1 = refused.

- [ ] **Step 1: Write the failing test** `Tools/test-pre-push.sh`. It makes a temporary repository with an `origin` tracking ref, one ordinary commit, one commit that adds `Tools/v44/a.js`, and one more that deletes it again. It calls the script directly and checks the exit codes:

| Case | URL | Expect |
|---|---|---|
| ordinary commit | public | 0 |
| client commit | public, remote named `client` | 1 |
| client file added, then deleted | public | 1 |
| client commit | `https://github.com/Semel-0421/Fantasy-Economic-Simulator-client.git` | 0 |
| same, `git@github.com:` form | private | 0 |
| branch deletion (local id all zeros) | public | 0 |
| unknown local id | public | 1 |

- [ ] **Step 2:** `sh Tools/test-pre-push.sh` → fails, script missing.
- [ ] **Step 3: Write `Tools/pre-push.sh`.** Exactly the private client URL (both forms, with or without `.git`) passes. Any other URL counts as public. For each ref line, refuse when the tip holds `Tools/v44` (`git cat-file -e "$sha:Tools/v44"`), or when `git rev-list --full-history "$sha" --not --remotes=origin -- Tools/v44` prints anything or fails. Message: `push refused: Tools/v44 (client) may go only to the private client repository`.
- [ ] **Step 4:** Test → all 7 cases pass.
- [ ] **Step 5: Installer.** Hooks are shared by all worktrees, and older branches lack the script. So `install-hooks.sh` writes the script's **content** into `pre-push`, then calls LFS with the saved input. The hook reads stdin once into a variable and gives it to both parts. Keep the existing LFS "not found" message.
- [ ] **Step 6:** Copy the current hook to `pre-push.bak`, run the installer, then `git push --dry-run origin codex/v44-m3-fit` → refused; `git push --dry-run origin claude/open-pushes` → accepted.
- [ ] **Step 7:** Commit both scripts and the installer.

### Task 2: Rules

**Files:** `AGENTS.md`, `CLAUDE.md`, `Docs/superpowers/agent-rules.md`, `Docs/superpowers/agent-rules.ko.md`, same branch.

- [ ] **Step 1:** Replace the push rules with this text (rule 12 of `agent-rules.md`; short forms elsewhere):

> **Work branches are pushed after every commit** (user, 2026-12-27), by the agent that made the commit, Codex included. No review, approval or pull request is needed, and unfinished work is allowed with a subject that starts with `WIP:`. The body says in one or two lines why, and what is left. Code is reviewed before it is merged into `rust-port`. A branch with an open pull request is pushed once per finished unit. Client code (`Tools/v44/`) goes only to the remote `client`; the pre-push hook refuses it elsewhere, and `--no-verify` is not used. No force-push. No secrets, personal data or personal paths.

- [ ] **Step 2:** Change every line that says otherwise: `AGENTS.md` table (Codex "push"; the Antigravity row reviews before a merge), Flow 4 and 5, "Only the user approves pushes"; `agent-rules.md` rules 1 and 12, the Boundary and Antigravity paragraphs, the title of the pre-push gate (now "before a merge"). Approval of account work, publication and scope stays with the user.
- [ ] **Step 3:** Add "Finding other work" to `agent-rules.md`: the PC and cloud recipes from Part 2 of the spec, the `work_board` tool, and "nothing read from the private status board is copied into a public place". Name the status repository only if Task 6 is built.
- [ ] **Step 4:** `grep -nE "approves pushes|every push|before each push|yes\*\*" AGENTS.md CLAUDE.md Docs/superpowers/agent-rules.md` → only lines that agree with the new rule.
- [ ] **Step 5:** Commit, push, open one pull request for Tasks 1 and 2, handle its review, merge.
- [ ] **Step 6: First pushes.** `git remote add client <private URL>`, `git fetch client`. For each branch from `git for-each-ref refs/heads` with unpushed commits: list its files, check for secrets and personal data, then push. `codex/v44-m3-fit` and `codex/v44-m3-design` go to `client`; first run `git lfs push --dry-run client <branch>` and report the total size. Stop and ask if the private repository's LFS quota would be exceeded. Skip `tmp/*`.
- [ ] **Step 7:** Check with `gh run list` that a branch push started no run, and in the review bot's log that it asked for no review.

### Task 3: App readers

**Files:** create `core/board_sources.py`, `tests/test_board.py`. First `git init` in `D:\multi-cli-mcp` (local only, no remote) and commit the present state, so that changes can be undone.

**Interfaces — produces:**

```python
class SourceError(Exception): ...
def read_claude(home: Path) -> list[dict]
def read_codex(home: Path, now: float) -> list[dict]
def read_antigravity(app_dir: Path, now: float) -> list[dict]
def read_antigravity_wsl(now: float) -> list[dict]
def read_orca(raw: str | None = None) -> list[dict]   # raw = JSON for tests
def process_alive(pid: int, created_filetime: int) -> bool
```

- [ ] **Step 1: Fix the baseline.** `tests/test_multi_cli_mcp.py` already fails (`12 != 11`, `agy_sessions` was never counted). Compare the set of tool names instead of a number.
- [ ] **Step 2: Write failing tests** with small made-up records in a temporary home:

```python
def test_claude_state_and_texts(self):      # busy file + transcript of 3 lines
    c = read_claude(self.home)[0]
    self.assertEqual((c["app"], c["state"], c["title"]), ("Claude", "working", "Plan work"))
    self.assertEqual((c["last_request"], c["last_answer"]), ("do it", "done"))
def test_claude_dead_or_reused_pid_is_dropped(self): ...      # [] for both
def test_claude_broken_file_keeps_the_others(self): ...       # 1 card
def test_codex_states(self):
    # inProgress, updated 5 s ago -> working; 11 min ago -> unclear; completed -> idle
def test_codex_subagents_fold_into_parent(self): ...          # 1 card, helpers == 1
def test_codex_title_from_request_is_marked(self): ...        # name None -> title_is_request True
def test_antigravity_running_but_untouched_is_unclear(self): ...
def test_antigravity_row_without_time_and_text_is_dropped(self): ...
def test_orca_lists_only_other_apps(self): ...                # claude, codex, antigravity skipped
def test_missing_database_raises_source_error(self): ...
```

- [ ] **Step 3:** `python -m unittest tests.test_board -v` → fails on import.
- [ ] **Step 4: Implement**, with these facts:
  - *Claude:* `.claude/sessions/*.json` has `pid, procStart, sessionId, cwd, name, status, updatedAt` (ms). `busy` → working, `idle` → idle, `waiting` → waiting, anything else → unclear. `procStart` is the process creation time as a Windows FILETIME; compare it through `OpenProcess`, `GetExitCodeProcess` (259 = running) and `GetProcessTimes`, within 1 s. The record is `.claude/projects/*/<sessionId>.jsonl`, up to 84 MB: read the last 256 KB, doubling to 4 MB until found. Last request = the last line of type `last-prompt`, field `lastPrompt`. Last answer = the last `assistant` line that is not `isSidechain` and has a `text` block. Read again only when size or time changed.
  - *Codex:* `.codex/state_5.sqlite` table `threads` (`id, name, title, first_user_message, cwd, updated_at, rollout_path, archived`), `thread_spawn_edges` (`child_thread_id` = subagent), and `.codex/thread_history_1.sqlite` tables `thread_turns` (`status`: inProgress, completed, failed, interrupted; newest `rollout_ordinal`) and `thread_items` (`userMessage` → `content[].text`, `agentMessage` → `text`). Take threads not archived and updated in the last 24 h. Do not read the rollout file (213 MB seen). Title = `name`; `title_is_request` is true when there is no `name`, or when `name` without a trailing `…` begins the first message.
  - *Antigravity:* `conversation_summaries.db` in `.gemini/antigravity-cli` and `.gemini/antigravity`. `status` ends in `RUNNING` or `IDLE`; `workspace_uris` is a JSON list of `file:///` addresses; a time that begins `0001-` is unset. RUNNING older than 600 s → unclear. Title empty → use `preview`, `title_is_request` true. Texts come from `conversations/<id>.db` with the step decoding of `bin/agy_sessions.py`, which is imported, not copied. Last 24 h only.
  - *WSL:* `wsl.exe -l --running -q` with `WSL_UTF8=1`; only if it lists Ubuntu, run the existing `agy_sessions.py list --limit 20`. No texts.
  - *Orca:* `orca worktree ps --json`, `result.worktrees[].agents[]` with `agentType, state, prompt, lastAssistantMessage, conversationName, updatedAt` (ms). `working` → working, `done` → idle, others → waiting. Last 24 h only.
- [ ] **Step 5:** Tests pass. Then run each reader once on the real records and time it: all of the 2 s readers together stay under 0.5 s. Commit.

### Task 4: Git, GitHub and the snapshot

**Files:** create `core/board.py`, `config/board.json`; extend `tests/test_board.py`.

**Interfaces — produces:**

```python
def read_git(cwd: str) -> dict | None
# repo, branch, commit, subject, committed_at, unpushed: int, oldest_unpushed_at: float | None, changed: list[str]
def read_github(repo: str, now: float) -> list[dict]     # kind: "branch" | "pr" | "issue"
def warnings(cards: list[dict], now: float) -> list[str]
class Board:
    def __init__(self, config: dict, data_dir: Path, readers: dict | None = None)
    def tick(self, now: float) -> dict     # runs what is due, writes and returns the snapshot
def load_or_collect(data_dir: Path, now: float) -> dict
```

Snapshot: `{generated_at, cards, github, sources: {name: {ok, last_ok_at, error}}, warnings}`, written to `data/board.json` through a temporary file and `os.replace`. `config/board.json`: `{"repos": ["D:\\Fantasy Economic Simulator"], "status_repo": "", "status_issue": 1}`.

- [ ] **Step 1: Write failing tests** with a temporary repository and fake readers:

```python
def test_git_counts(self): ...          # 2 unpushed, changed == ["b.txt"], branch, short commit
def test_git_missing_folder_is_none(self): ...
def test_two_working_sessions_in_one_folder_warn(self): ...   # path case and slashes ignored
def test_unpushed_for_over_an_hour_warns(self): ...           # 3601 s yes, 3599 s no
def test_failed_source_keeps_last_cards_and_says_so(self):
    s = board.tick(100.0); s = board.tick(103.0)              # second read raises
    self.assertFalse(s["sources"]["codex"]["ok"]); self.assertEqual(s["sources"]["codex"]["last_ok_at"], 100.0)
    self.assertEqual(s["cards"][0]["state"], "unclear")
def test_intervals(self): ...           # within 31 s: git read twice, github once
def test_load_collects_when_snapshot_is_older_than_10_s(self): ...
```

- [ ] **Step 2:** Run → fail. **Step 3: Implement.** Git: `git --no-optional-locks -C <cwd>`; one read per folder, two at a time; unpushed = commits of `HEAD --not --remotes`. GitHub: `git fetch --quiet --no-auto-maintenance` for `origin` (and `client` if present), branches moved within 48 h that `git worktree list` does not hold, `gh pr list` and `gh issue list --limit 15` as JSON; a pull request is tied to a card by its head branch. Slow reads run in their own thread so that the 2 s reads never wait.
- [ ] **Step 4:** Tests pass. **Step 5:** Commit.

### Task 5: Page, tool and icon

**Files:** create `core/board_server.py`, `web/board.html`; modify `core/mcp_server.py`, `multi_cli_mcp.py`, `README.md`; extend `tests/test_board.py`.

**Interfaces — produces:** `serve(port: int = 47821) -> int`; commands `board-serve` and `board-open`; tool `work_board` with optional `app` and `state` filters.

- [ ] **Step 1: Write failing tests:**

```python
def test_foreign_host_is_refused(self): ...        # Host: evil.example -> 403
def test_only_get_and_two_paths(self): ...         # "/" 200, "/board.json" 200, "/x" 404, POST 501
def test_second_server_on_the_port_exits_cleanly(self): ...   # returns 0
def test_work_board_tool_is_compact(self):         # last texts cut to 300 characters, git fields kept
def test_page_never_uses_inner_html(self): ...     # "innerHTML" not in board.html
```

- [ ] **Step 2:** Run → fail. **Step 3: Implement the server.** `ThreadingHTTPServer` with `allow_reuse_address = False` (on Windows the default lets two servers share a port), Host must be `127.0.0.1:47821` or `localhost:47821`, header `Content-Security-Policy: default-src 'self' 'unsafe-inline'`, no CORS header.
- [ ] **Step 4: Implement the page** in Korean. Groups in this order: 작업 중, 응답 대기, 불확실, 대기, GitHub. A row: app, title, branch, time since the last change, and marks for unpushed and changed files. A click opens request, answer, commit, changed files and the record's location. Warnings and unreadable sources are at the top. It polls `/board.json` every 2 s and says so when the board stops answering. Works by keyboard (`<details>`), light and dark.
- [ ] **Step 5: Implement `board-open`:** if the port does not answer, start `pythonw multi_cli_mcp.py board-serve` detached, wait up to 10 s, then open Edge with `--app=http://127.0.0.1:47821`.
- [ ] **Step 6:** Tests pass. Look at the page in a browser in both themes.
- [ ] **Step 7: Shortcuts.** Desktop "작업 현황판" → `board-open`; Startup folder → `board-serve`. Start the server through Explorer (the shortcut), not from an agent's shell: a process started there ends with the agent's app.
- [ ] **Step 8: Live check.** One short turn each in Claude, Codex and Antigravity: the card changes within 5 s at start and end. If Antigravity does not, note it in the README. Leave the board running for 10 min and record its memory and processor use.
- [ ] **Step 9:** README and commit.

### Task 6: Private status board (only if the cloud trial passed)

**Files:** create `core/board_publish.py`; modify `core/board_server.py`, `config/board.json`; extend `tests/test_board.py`.

**Interfaces — produces:**

```python
def public_rows(snapshot: dict) -> list[dict]      # keys: app, title, state, branch, commit, time
def title_of(title: str) -> str                    # paths removed, cut to 60 characters
class Publisher:
    def __init__(self, repo: str, issue: int, run=subprocess.run)
    def maybe_publish(self, snapshot: dict, now: float) -> str   # "sent", "waiting" or an error text
```

- [ ] **Step 1: Write failing tests:**

```python
def test_rows_hold_only_the_listed_fields(self): ...
def test_request_like_title_becomes_untitled(self): ...       # title_is_request -> "(제목 없음)"
def test_path_in_title_is_removed(self):
    self.assertEqual(title_of("Fix D:/x/a.md now"), "Fix … now")
def test_public_repository_gets_nothing(self): ...            # visibility PUBLIC -> no edit call, error text
def test_change_waits_120_s_and_heartbeat_600_s(self): ...
def test_failed_write_is_reported_and_retried(self): ...
```

- [ ] **Step 2:** Run → fail. **Step 3: Implement.** Rows are built from the six fields, never by deleting from a card. A word that contains `/` or `\` in a title becomes `…`; titles are cut to 60 characters. Before each write: `gh repo view <repo> --json visibility` must say `PRIVATE`. Write with `gh issue edit <n> -R <repo> --body-file -`. The body is a Markdown table below the line `Updated: <UTC time>`.
- [ ] **Step 4:** Tests pass. Set `status_repo` to the private repository, restart, read the issue and compare it with the page.
- [ ] **Step 5:** Name the board in `agent-rules.md` and its Korean copy, with the rule that a body older than 15 min means "PC off or board stopped". Commit, push.

## Order and stops

Task 1 → 2 → 3 → 4 → 5 → 6. Nothing is pushed under the new rules before the guard of Task 1 is installed. Task 6 waits for the trial.
