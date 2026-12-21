# .agents — the neutral source of agents, skills and coordination

| Path                     | What                                                                                                                                         | In git               |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------- | -------------------- |
| `config.json`            | harnesses to render for, model tiers, code map and worktree settings                                                                         | yes                  |
| `agents/<name>.md`       | subagents: frontmatter `name`, `description`, `tools` (`read`, `search`, `edit`, `shell`, `web`), `tier` (`strong`/`fast`); body = the brief | yes                  |
| `skills/<name>/SKILL.md` | project skills, Agent Skills format                                                                                                          | yes                  |
| `skeletons/`             | starting points for new agents and skills                                                                                                    | yes                  |
| `board/`                 | coordination of parallel sessions (sessions, findings, claims); created by `agents board`                                                    | **no** (git-ignored) |

Harness folders (for example `.claude/agents/`, `.claude/skills/`) are **generated** from here by
`agents sync`. Edit the source here, then sync; `agents check` fails when a
generated copy drifts. In a harness that has no rendered copy, spawn a generic subagent with the
agent file as its brief, and open a skill's `SKILL.md` when the routing table points to it.
