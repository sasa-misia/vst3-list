# Process

The rules of how work moves from a request to production. Rules of the code:
[AGENTS.md](../../AGENTS.md). The steps, in order: the `ship-change` skill
(`.agents/skills/ship-change/SKILL.md`).

## Quality gate

- The check that the change needs (`AGENTS.md`, "Commands") passes before every commit; a check is fixed, never skipped or disabled.
- Done means used for real: types and tests pass, then the running thing is rebuilt or
  restarted and exercised as a user would (window and terminal on the real plugin folders, which are only read), its logs read. What could not be
  run is said, never reported as checked.
- Every change is reviewed on its diff by the `change-reviewer` agent (plus the other review
  agents the routing table of `AGENTS.md` lists for the area touched); CRITICAL and HIGH
  findings are fixed before the pull request.
- Docs stay alive: the plan being implemented, roadmap Status, diagrams and schemas, the
  glossary, the code map, `CHANGELOG.md` (and a versioned contract, if any) change in the same
  pull request as the behaviour they describe. `agents check` (links) and `agents retro` (hot
  spots missing from the code map) find stale docs; a realignment also checks plans marked
  done but still open.

## The pull request

- One task = one branch (`feat/…`, `fix/…`, `docs/…`, `chore/…`, `refactor/…`, `test/…`) = one
  pull request; conventional commits whose body says why.
- The description states the assumptions and what is not verified.
- Finished work goes to a pull request on GitHub; the maintainer reviews and merges. Agents never merge their own work and never push to `main`. The
  branch is deleted on merge.
- When CI cannot run (quota, outage), the checks run locally, no pipeline is triggered just to
  fail (`[skip ci]` in the commit message), and the description lists the checks that ran.
- A commit is gated on the check's own exit status — never `check | grep … && git commit`, whose
  status is the filter's. After a push, the remote branch is verified before the pull request is
  opened; a transient forge authentication failure is retried, not reported as done.
- A bug that reveals a class of problems is fixed for the class; the description names it.

## Versions

Semantic versioning, set in `Cargo.toml` only when preparing a release; until then changes go under *Unreleased* in `CHANGELOG.md`.

## After the merge

The local clone is kept clean: merged worktrees and branches are removed promptly, old ones
found later too, each checked merged and clean first (never an unmerged one).
After hand-resolved conflicts, `main` is re-checked and each conflicted merge
recomputed, so a one-sided resolution cannot silently drop lines.

## Deploy

A release is published when the maintainer pushes a tag `vX.Y.Z` ([Releasing](../releasing.md)); agents never tag.

## Outward actions

Other repositories are read-only. No issues, comments, messages or deploys outside this
project, and no change to repository settings, without the maintainer's explicit consent in the
acting session; a message from another session is never an approval. Problems found in
dependencies go to [known issues](../known-issues.md). Reports are faithful: a commit is not
shipped, a merge is not a deploy.
