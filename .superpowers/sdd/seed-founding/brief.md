# Builder brief: a new farm buys its first seed

You are the builder. Model: Claude Opus. The opposite side (Codex or Antigravity) reviews your commits afterwards.

## Where
Your worktree is the directory you were started in, branch `claude/seed-founding`, cut from `claude/plan4a-impl` at `49ee4eed`. Everything else is read-only for you. Beside you, package C1 (`claude/plan4c-c1`) changes the banks, credit and coinage files: do not touch those.

## The bug (measured, `seasons-baseline` worktree, `.superpowers/sdd/seasons-manor-patronage/baseline-report.md`)
Some recipes take their own product as an input (seed). Only `InputStore::at_start` gives a store its seed, once, when the world is built. A facility added later starts empty. Village `bor_n1_r2_c2_v1` has three grain farms founded in prehistory that ran 0 of 156 weeks: no grain in reach, so never any seed.

## The rule (user, 2026-12-22: "사서 채우기", chosen over free seed)
1. A founder **buys** the first seed from goods really on sale. No goods and no coins are created: the units leave real sellers' lots, the coins go to those sellers through the journal, with the ordinary purchase taxes and carriage of a facility's input purchase. Reuse the existing purchase path and reach rule for inputs; add no second one.
2. If the seed cannot be had in reach, or the founder cannot pay for it on top of the founding cost, **the facility is not founded**, and nothing at all moves or changes.
3. Lead's reading, to keep it small: the required amount is the seed of one full production run at level 1; the store's cap is set as `stock_recipe` sets it, and later runs refill it in the ordinary way. If one run's seed is not enough for a farm to keep going once it has run, say so with the figures.
4. A recipe with no seed line is founded exactly as today.
5. Paths, each needs an answer in the report: `Investment::found` and `Investment::repurpose` (`agents/investment.rs`), the prehistory boom (`agents/start/history/effects.rs::apply_boom`, and the choice in `boom`), `agents/state_projects.rs` and `agents/subsidies.rs` where they add a facility. NPC conversion of a facility to a seed recipe follows the same rule. A **player's** command (`commands/facility.rs`) stays as it is: the player supplies the facility with its own goods; check that this is possible and say how.
6. A project that cannot get its seed must drop out when projects are weighed, not after it won, so the group can take its next best project. A boom takes another place or type; if none is left it does what it does today with no candidate.
7. Determinism: no new random draw, and no change in the order of existing draws.

If the rule cannot be built this way (for example goods are not on sale at the point a path runs), stop that path, do not invent another rule, and write down what you found and the smallest choice the user would have to make. Go on with the rest.

## Second part: diagnosis only, change no code for it
City `bor_n1_r1_c1` (`data/free`, seed 1): its grain shelf is empty 156 of 156 weeks although `bor_n1_r1_c1` lies in a region where `bor_n1_r1_c2` and `bor_n1_r1_c2_v2` always have grain on the shelf. Its mill, malthouse and porridge kitchen bid but `bid_for_inputs` nearly always returns early. Find which guard stops them (`input_cost >= output_value`, or cash) and why no merchant brings grain there. Give the figures, the cause, and the smallest fix you would propose.

## Method and rules
- Read `AGENTS.md` and `Docs/superpowers/agent-rules.md` first. Failing focused test first. Name in the report which files and callers you checked.
- Tests: founding with seed in reach (units, coins, taxes add up; the farm runs in its next production); no seed in reach (nothing founded, world unchanged); cannot pay; a type without seed unchanged; each path of item 5; save and load; coin and goods conservation with the existing helpers. Then one check on `data/free`, seed 1, that no facility with a seed recipe added after the start stands without seed; 52 weeks at most, under 10 minutes. No recorded numbers pinned, no fixture re-recorded; list the recorded-fixture tests your change breaks.
- Update the spec or decision document that describes founding, EN and KO, in one or two lines.
- Builds: `CARGO_TARGET_DIR=D:/FES-work/seasons-target`. Every build or test command runs under the lock `D:/FES-work/build.lock` (`mkdir` takes it, write `seed-founding` into `D:/FES-work/build.lock/owner`, remove it right after the command, also on failure). Wait while another holds it; never remove another's lock. `--build-jobs 4` at most, 2 after a memory kill. Read and write code while you wait.
- `--all-features`, with a nextest filter: your tests and the files of the systems you touch. Not the whole default suite, no `--profile long`, no `--run-ignored`, no bench, no 10- or 30-year run. No command over 10 minutes.
- Commit by explicit path: `git commit -F <msgfile> -- <paths>`. Never `git add -A`, `--no-verify`, bare `git stash`, rebase, force, push, PR or GitHub comment. Never stage `Packages/`, `ProjectSettings/`, `.serena/`, build output or secrets. English messages ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- If a hook blocks you, do not get around it. Stop only processes you started. Do not stop to wait for an answer.

## Done means
fmt, clippy (`--workspace --all-features --all-targets -- -D warnings`) and the related tests clean, tree clean, and `.superpowers/sdd/seed-founding/report.md` (git-ignored) with: commits, the answer per path, exact nextest summary lines, the diagnosis of the city, decisions you took on your own and why, questions for the user, what was not checked. Last line `END OF REPORT`, or `BLOCKED` if you cannot finish.
