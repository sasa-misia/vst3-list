# Parallel work with agents

How several sessions (agents or people) work at the same time without stepping on each other,
and share what they learn instead of re-reading the code. Product and code rules:
[AGENTS.md](../../AGENTS.md).

## The central agent routes

The session the user talks to keeps the user unblocked: quick things it does itself; wide
searches go to a subagent; independent pieces of one change go to parallel subagents; a separate
task gets its own session and worktree; commands longer than ~2 minutes run in the background.
It checks every delegated result before reporting it done.

## One task, one worktree, one branch

- Code-writing sessions work in their own worktree (`.claude/worktrees/`) on a branch named
  after the change, cut from the up-to-date `main`. The main checkout stays on
  `main`.
- Nothing to copy: Cargo downloads and builds what it needs.

## The board

`.agents/board/` in the main checkout (git-ignored, shared by every worktree of the machine;
`agents board` creates it if missing and prints its path, sessions and claims):

- `sessions.md`: one block per active session — name/id, branch, worktree, owned files, claimed
  hot spots, ports, state. Added at start, kept current, marked done when the pull request opens.
- `findings/<topic>.md`: reusable knowledge — measurements, traps and fixes, where things live.
  Short, dated, with paths. Read before exploring; write after learning something non-obvious.
  What must outlive the task goes into `docs/` in the pull request.
- `claims/<slug>/`: `agents claim <slug> <you>` claims a hot spot atomically (fails if taken);
  `agents release <slug> <you>` frees it (only the owner that claimed it can).

## Owning files and hot spots

Each session owns its task's folders; editing a file another session owns needs a message to
that session first. Hot spots ([code map](../codemap.md)) are claimed before editing; keep the
edit to your own paragraph and rebase early.

## Ports

No servers.

## Model tiers

`strong`: planning, design, domain rules, reviews, anything changing outputs users rely on.
`fast`: searches, tests for decided behaviour, renames, fully specified mechanical edits,
running checks. Doubtful fast work is redone on `strong`, not patched. Tier → model mapping:
`.agents/config.json` (`tiers`), nowhere else.

## Sibling branches

- Before reporting several pull requests ready, check every pair of open sibling branches:
  `git merge-tree --write-tree <a> <b>` (exit status 1 = conflict). When two clash, merge one
  into the other ahead of time and state the merge order in both descriptions.
- New work that needs an unmerged branch is stacked on it, and the description says so.
- Heavy tests (whole-repository parses, large samples) carry an explicit generous timeout; a
  test that fails under load and passes alone is reported as such and given a timeout.

## Briefing a session or subagent

Name: the goal and what done looks like; the base branch; the files to read first (code map,
findings); the files it owns and the files it must not touch; its ports; the checks to run;
where the result goes.
