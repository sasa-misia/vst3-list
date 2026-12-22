---
name: ship-change
description: The steps that take finished work out of this repository — checks, review, branch, commit, push, pull request for review, cleanup after the merge, deploy per the project's rule. Use when work is done and should be committed, when opening a pull request, after a merge, or when asked to deploy.
---

<!-- generated from .agents/skills/ship-change/SKILL.md — edit the source, then run sync -->

# Ship a change

The rules behind these steps: [docs/agents/process.md](../../../docs/agents/process.md).

## 1. Before committing

1. Run the check that the change needs (`AGENTS.md`, "Commands") until it passes, judged by its own exit status (never through a
   pipe such as `| grep`, whose status is the filter's).
2. Run the `change-reviewer` agent on the diff; fix CRITICAL and HIGH findings.
3. If the change is visible to users, use it for real: rebuild or restart what does not reload
   by itself, then run it as a user would (window and terminal on the real plugin folders, which are only read) and read its logs; fix what turns
   up. Otherwise write in the description that it was not checked.
4. Update in the same change: docs, the plan (done / changed / next), the roadmap item,
   `CHANGELOG.md` and the version (Semantic versioning, set in `Cargo.toml` only when preparing a release; until then changes go under *Unreleased* in `CHANGELOG.md`.); remove code the change left unused.
5. If agent files or docs changed: `agents sync`, then `agents check`.

## 2. Commit and pull request

1. `git switch -c <type>/<short-name>` (never on `main`).
2. Commit with a conventional message whose body says why (and names intended snapshot or
   golden-file changes).
3. `git push -u origin <branch>`; check it arrived (`git ls-remote --heads origin <branch>`,
   retry a transient auth failure), then open the pull request against `main` (or
   the unmerged branch it stacks on, said in the description) with the template filled and
   branch deletion on merge. With the GitHub CLI: `gh pr create`.
4. Check the pipeline; fix a red one on the same branch. Do not merge. With other open sibling
   branches: `git merge-tree --write-tree <a> <b>` for each pair; on a clash, merge one into
   the other and state the merge order in both descriptions.
5. Update your block on the board: pull request open, with its link.
6. Run the `retrospective` skill (usually: nothing to change).

## 3. After the merge (check its state first, never assume)

1. In the main checkout: `git switch main && git pull --ff-only`.
2. If the task's worktree has no uncommitted changes and its branch is merged
   (`git branch --merged`): `git worktree remove <path>`, `git worktree prune`.
3. `git branch -d <branch>` (never `-D`); mark the board block done.
4. If the merge had hand-resolved conflicts: run `bash scripts/check.sh` on `main`;
   for each conflicted merge, `git merge-tree --write-tree <parent1> <parent2>` and diff the
   result against the real merge for the conflicted files.
5. Say in one line what was removed and what was kept.

## 4. Deploy

Follow the Deploy section of [docs/agents/process.md](../../../docs/agents/process.md), and only
after the merge.
