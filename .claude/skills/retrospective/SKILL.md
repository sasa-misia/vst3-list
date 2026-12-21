---
name: retrospective
description: A two-minute look back at the end of a task or session — what went well, what went wrong, repeated corrections from the maintainer, repeated failures, wasted exploration — that proposes or applies at most one or two small improvements to the rules, agents, skills or code map, and usually concludes that nothing needs to change. Use at the end of every task (after the pull or merge request is open), at the end of a long session, when the maintainer corrects the same thing twice, or when `agents retro` reports something.
---

<!-- generated from .agents/skills/retrospective/SKILL.md — edit the source, then run sync -->

# Retrospective

Doing nothing is the normal outcome. The point is to catch the few things that would make the
next session faster or safer, without churn and without growing the context agents load.

## 1. Gather the signals (no reading of new files)

From this task's conversation and its diff:

- **Corrections**: did the maintainer correct how the work was done? The same correction a
  second time (here or in [lessons](../../../docs/agents/lessons.md)) is a rule candidate.
- **Repeated failures**: the same check, test or CI step failing the same way twice.
- **Wasted exploration**: searching many files for something the code map, a doc or a finding
  should have said in one line.
- **Manual procedures**: a multi-step procedure done by hand that has come up before.
- **Stale or wrong guidance**: a doc, rule or skill step that was out of date or misleading.
- **Docs behind the code**: roadmap, plan, diagram or schema, glossary or code map not updated
  in the task's pull request; a plan step marked done but still open.
- **A recurring task type** with no skill or agent: take stock of the existing ones first
  (`evolve-workflow`, step 4).
- **A class behind the instance**: the bug fixed here exists elsewhere in the same form.
- **A milestone**: a release, a big feature landed, a rule added or tightened — the moment for
  a realignment (`evolve-workflow`, "Periodic realignment").

Also run `agents retro`: it reports mechanical signals (frequently changed files missing from
the code map's hot spots, `AGENTS.md` near its limit, unpromoted lessons, stale findings).

## 2. Decide — most signals need nothing

| Signal                                          | Smallest useful action                                   | Apply directly?                                       |
| ----------------------------------------------- | -------------------------------------------------------- | ----------------------------------------------------- |
| something non-obvious learned about the code    | a finding on the board, or a row in `docs/codemap.md`    | yes                                                   |
| a correction or failure seen for the first time | a lesson in `docs/agents/lessons.md`                     | yes                                                   |
| the same correction or failure a second time    | a rule, skill step or agent check, via `evolve-workflow` | in a pull request                                     |
| stale or wrong guidance                         | fix it where it lives                                    | in the task's pull request if related, else a new one |
| a class behind the fixed instance               | fix the class, or a plan item if it is large             | in the task's pull request if small, else a new one   |
| a milestone                                     | propose a realignment to the maintainer                  | only with explicit approval                           |
| anything touching a pillar                      | ask the maintainer; never weaken one                     | only with explicit approval                           |

At most two changes per retrospective; when one adds a line, look for one to remove. The
retrospective proposes; rules pass the bar of `evolve-workflow`, and pillar changes wait for
the maintainer's approval.

## 3. Report in one line

"Retrospective: nothing to change." — or what was changed or proposed, and why. Changes to rules,
agents, skills or adapters are logged in
[docs/agents/workflow-changelog.md](../../../docs/agents/workflow-changelog.md) by
`evolve-workflow`; a retrospective that changes nothing leaves no trace.
