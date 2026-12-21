---
name: evolve-workflow
description: Changes how agents work in this repository, safely — records a lesson after a correction or a recurring problem, turns it into a rule only when it clears the quality bar and at the smallest level that applies, chooses an existing skill or agent before creating one, adapts to a new harness or model, runs periodic realignments, and logs every change, without ever weakening the pillars. Use when the maintainer corrects the way work is done, states a new preference or vision, when the same problem happens a second time, at a milestone, or when asked to add an agent, a skill or a harness.
---

<!-- generated from .agents/skills/evolve-workflow/SKILL.md — edit the source, then run sync -->

# Evolve the workflow

## 1. Record the lesson

At the top of [docs/agents/lessons.md](../../../docs/agents/lessons.md): date, what happened,
**Rule**, **Why**, **How to apply**, **Promoted to**. Never rewrite a lesson; supersede it.

## 2. Pass the quality bar, then choose the smallest home

A rule is added or changed only if it applies across the project (a principle usable in any
area, never a trivial or one-off rule), states its why and where it applies, and cannot merge
into an existing rule. Prefer a test or guard over prose, a skill over `AGENTS.md`:

| Applies to…                            | Goes to…                                                    |
| -------------------------------------- | ----------------------------------------------------------- |
| something a check can verify           | a test or a lint rule                                       |
| almost every task                      | `AGENTS.md`, one line + a link to the detail                |
| one area of code                       | that area's doc, `docs/codemap.md`, or a nested `AGENTS.md` |
| one recurring kind of task             | a skill in `.agents/skills/`                                |
| one review dimension                   | an agent in `.agents/agents/`                               |
| a tool's behaviour, a model, a harness | `.agents/config.json`, `scripts/agents.*`                   |
| only the current task                  | the board's `findings/`, nowhere else                       |

## 3. Check it against the pillars

A rule may make a pillar stricter, never weaker ("skip tests here", "default the missing
value"): stop and ask the maintainer, record the answer as an ADR. Pillars change only on the
maintainer's explicit instruction, by ADR.

## 4. Make the change

- Merge into the existing rule; prune rules that no longer earn their place.
- **Skill or agent: take stock before creating.** Look at what exists — this repo's
  `.agents/`, the maintainer's personal and global skills and agents, those installed in the
  harness, the setup skill's catalogue — and propose: vendor one into `.agents/` (adapted, its
  source named in it), leave it global, or create one. Create only when none fits and the task
  has come up twice (or the maintainer asks): from `.agents/skeletons/`, with one clear trigger,
  a "when not to use", no overlap with an existing one, ≤ 60 lines; one responsibility, agents
  read-only unless editing is their job, the lowest tier that does the job. Add its row to the
  routing table. Links inside a skill are relative to `.agents/skills/<name>/`.
- New harness: `.agents/config.json`, an adapter if needed. Then `agents sync`, `agents check`.

## 5. Log it and ship it

A row in [docs/agents/workflow-changelog.md](../../../docs/agents/workflow-changelog.md) (date,
trigger → lesson, change, files); ship with `ship-change`.

## Periodic realignment (at milestones, with the maintainer's go-ahead)

1. Read-only audits by layer (domain, surfaces and storage, measured performance, docs) in
   parallel subagents, each checking one commit against `AGENTS.md`, with `file:line` evidence.
2. A plan from [the plan template](../../../docs/plans/TEMPLATE.md): **waves of small independent
   pull requests** (disjoint files run in parallel; dependent items in a later wave).
3. Each pull request updates its item's state in the plan. A class of problem with no guard
   becomes a lesson, preferably a test or ratchet.
