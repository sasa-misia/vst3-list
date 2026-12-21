"""Project tool for the agentic workflow: checks the agent setup, renders harness adapters from .agents/, prints the code map, prepares worktrees and claims hot spots on the board.

Python 3.9+ standard library and git only. Same behaviour as scripts/agents.mjs (keep one of the two).
Usage: python scripts/agents.py <check|sync|codemap|retro|worktree-setup|claim|release|board> [args]
"""

from __future__ import annotations

import calendar
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from urllib.parse import unquote

GENERATED = "generated from .agents/"
NEUTRAL_TOOLS = ["read", "search", "edit", "shell", "web"]
TIERS = ["strong", "fast"]
SKIP_DIRS = {
    ".git",
    "node_modules",
    "dist",
    "build",
    "coverage",
    "__pycache__",
    ".venv",
    "venv",
    "target",
    ".agents",
    ".claude",
    ".worktrees",
}
DEFAULTS = {
    "harnesses": [],
    "tiers": {},
    "agentsMdMaxLines": 150,
    "codemap": {
        "sourceDirs": ["src"],
        "extensions": [".ts", ".tsx", ".js", ".mjs"],
        "hotSpotDocs": ["docs/codemap.md"],
    },
    "worktree": {"copy": []},
}
SUMMARY_MAX = 140
ADAPTER_MAX_LINES = 12


def read_text(path: Path) -> str:
    text = path.read_text(encoding="utf-8", errors="replace")
    return text.lstrip("﻿").replace("\r\n", "\n")


def write_text(path: Path, text: str) -> None:
    path.write_bytes(text.encode("utf-8"))


def git(args: list[str], cwd: Path) -> str | None:
    try:
        out = subprocess.run(
            ["git", *args], cwd=cwd, capture_output=True, text=True, check=True
        )
        return out.stdout.strip()
    except (OSError, subprocess.CalledProcessError):
        return None


def repo_root() -> Path:
    top = git(["rev-parse", "--show-toplevel"], Path.cwd())
    return Path(top).resolve() if top else Path.cwd().resolve()


def main_checkout(root: Path) -> Path:
    """The main checkout: where the shared board lives, also when called from a worktree."""
    common = git(["rev-parse", "--path-format=absolute", "--git-common-dir"], root)
    return Path(common).resolve().parent if common else root


def load_config(root: Path, warnings: list[str]) -> dict:
    path = root / ".agents" / "config.json"
    if not path.exists():
        warnings.append(".agents/config.json missing: defaults used")
        return DEFAULTS
    raw = json.loads(read_text(path))
    return {
        **DEFAULTS,
        **raw,
        "codemap": {**DEFAULTS["codemap"], **raw.get("codemap", {})},
        "worktree": {**DEFAULTS["worktree"], **raw.get("worktree", {})},
    }


def parse_frontmatter(text: str) -> tuple[dict, str]:
    """Splits `---` frontmatter of flat `key: value` lines from the body."""
    match = re.match(r"^---\n([\s\S]*?)\n---\n?([\s\S]*)$", text)
    if not match:
        return {}, text
    meta: dict[str, str] = {}
    for line in match.group(1).split("\n"):
        kv = re.match(r"^([A-Za-z][\w-]*):\s*(.*)$", line)
        if kv:
            meta[kv.group(1)] = kv.group(2).strip()
    return meta, match.group(2)


def list_of(value: str | None) -> list[str]:
    return [s.strip() for s in (value or "").split(",") if s.strip()]


def rel_posix(path: Path, base: Path) -> str:
    return path.relative_to(base).as_posix()


def walk(directory: Path, keep) -> list[Path]:
    if not directory.exists():
        return []
    found: list[Path] = []
    for entry in sorted(directory.iterdir()):
        if entry.is_dir():
            if entry.name not in SKIP_DIRS:
                found.extend(walk(entry, keep))
        elif keep(entry.name):
            found.append(entry)
    return found


def walk_all(directory: Path) -> list[Path]:
    """Every file under directory, without skipping (for skill folders)."""
    if not directory.exists():
        return []
    return [p for p in directory.rglob("*") if p.is_file()]


# ---------- sync: harness renderers ----------

CLAUDE_TOOLS = {
    "read": ["Read"],
    "search": ["Grep", "Glob"],
    "edit": ["Edit", "Write"],
    "shell": ["Bash"],
    "web": ["WebFetch", "WebSearch"],
}


def generated_note(source: str) -> str:
    return f"<!-- {GENERATED}{source} — edit the source, then run sync -->"


def with_note(text: str, source: str) -> str:
    meta, body = parse_frontmatter(text)
    if not meta:
        return f"{generated_note(source)}\n\n{text}"
    head = text[: len(text) - len(body)]
    return f"{head}\n{generated_note(source)}\n\n{body.lstrip(chr(10))}"


def agent_sources(root: Path) -> list[str]:
    directory = root / ".agents" / "agents"
    return sorted(p.name for p in directory.glob("*.md")) if directory.exists() else []


def skill_sources(root: Path) -> list[str]:
    directory = root / ".agents" / "skills"
    return (
        sorted(p.name for p in directory.iterdir() if p.is_dir())
        if directory.exists()
        else []
    )


def render_claude_code(root: Path, config: dict) -> tuple[dict[str, str], list[str]]:
    files: dict[str, str] = {}
    tiers = (config.get("tiers") or {}).get("claude-code", {})
    for file in agent_sources(root):
        name = file[:-3]
        meta, body = parse_frontmatter(read_text(root / ".agents" / "agents" / file))
        tools = [
            t for tool in list_of(meta.get("tools")) for t in CLAUDE_TOOLS.get(tool, [])
        ]
        model = tiers.get(meta.get("tier", ""))
        head = [
            "---",
            f"name: {meta.get('name', name)}",
            f"description: {meta.get('description', '')}",
        ]
        if tools:
            head.append(f"tools: {', '.join(tools)}")
        if model:
            head.append(f"model: {model}")
        head.append("---")
        note = generated_note(f"agents/{file}")
        files[f".claude/agents/{file}"] = (
            f"{chr(10).join(head)}\n\n{note}\n\n{body.lstrip(chr(10))}"
        )
    for skill in skill_sources(root):
        directory = root / ".agents" / "skills" / skill
        for path in sorted(walk_all(directory), key=lambda p: rel_posix(p, directory)):
            rel = rel_posix(path, directory)
            text = read_text(path)
            files[f".claude/skills/{skill}/{rel}"] = (
                with_note(text, f"skills/{skill}/SKILL.md")
                if rel == "SKILL.md"
                else text
            )
    return files, [".claude/agents", ".claude/skills"]


# One renderer per harness that loads subagents/skills from its own folder.
RENDERERS = {"claude-code": render_claude_code}


def is_generated(root: Path, rel: str) -> bool:
    """A file is generated when it, or its skill's SKILL.md, carries the note."""
    if GENERATED in read_text(root / rel):
        return True
    skill = re.match(r"^(.*/skills/[^/]+)/", rel)
    skill_md = root / skill.group(1) / "SKILL.md" if skill else None
    return bool(skill_md and skill_md.exists() and GENERATED in read_text(skill_md))


def plan(root: Path, config: dict) -> tuple[dict[str, str], list[str]]:
    """Expected generated files, and generated files on disk whose source is gone."""
    expected: dict[str, str] = {}
    stale: list[str] = []
    for harness in config["harnesses"]:
        render = RENDERERS.get(harness)
        if not render:
            continue
        files, folders = render(root, config)
        expected.update(files)
        for folder in folders:
            for path in walk_all(root / folder):
                rel = rel_posix(path, root)
                if rel not in expected and is_generated(root, rel):
                    stale.append(rel)
    return expected, stale


def sync(root: Path, config: dict) -> int:
    expected, stale = plan(root, config)
    written = 0
    for rel, text in expected.items():
        path = root / rel
        if path.exists() and read_text(path) == text:
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        write_text(path, text)
        written += 1
        print(f"wrote {rel}")
    for rel in stale:
        (root / rel).unlink()
        print(f"removed {rel} (source gone)")
    print(
        f"sync: {written} written, {len(stale)} removed, {len(expected) - written} unchanged"
    )
    return 0


# ---------- check ----------

ADAPTERS = {
    "claude-code": ["CLAUDE.md"],
    "gemini-cli": ["GEMINI.md"],
    "copilot": [".github/copilot-instructions.md"],
}
NATIVE = {
    "codex",
    "opencode",
    "cursor",
    "windsurf",
    "zed",
    "amp",
    "jules",
    "factory",
    "aider",
}


def walk_in(root: Path, folder: str, keep) -> list[str]:
    """Files under a folder of the root, relative and POSIX, without the SKIP_DIRS filter on it."""
    return sorted(rel_posix(p, root) for p in walk_all(root / folder) if keep(p.name))


def doc_files(root: Path) -> list[str]:
    top = [
        f
        for f in [
            "AGENTS.md",
            "README.md",
            "CLAUDE.md",
            "GEMINI.md",
            "CHANGELOG.md",
            ".github/copilot-instructions.md",
            ".github/pull_request_template.md",
        ]
        if (root / f).exists()
    ]

    def is_doc(name: str) -> bool:
        return name.endswith((".md", ".mdc"))

    nested = [
        *walk_in(root, "docs", is_doc),
        *[
            f
            for f in walk_in(root, ".agents", is_doc)
            if not f.startswith(".agents/board/")
        ],
        *walk_in(root, ".cursor/rules", is_doc),
        *walk_in(root, ".gitlab/merge_request_templates", is_doc),
    ]
    return top + nested


def strip_code(text: str) -> str:
    return re.sub(r"`[^`\n]*`", "", re.sub(r"```[\s\S]*?```", "", text))


def check(root: Path, config: dict, warnings: list[str]) -> int:
    errors: list[str] = []
    agents_md = root / "AGENTS.md"
    if not agents_md.exists():
        errors.append("AGENTS.md is missing")
    else:
        lines = len(read_text(agents_md).split("\n"))
        if lines > config["agentsMdMaxLines"]:
            errors.append(
                f"AGENTS.md has {lines} lines (limit {config['agentsMdMaxLines']}): move details down a level"
            )

    files = doc_files(root)
    ci = [
        ".gitlab-ci.yml",
        *walk_in(root, ".github/workflows", lambda n: n.endswith((".yml", ".yaml"))),
    ]
    for rel in [*files, ".agents/config.json", *ci]:
        if not (root / rel).exists() or rel.startswith(".agents/skeletons/"):
            continue
        for i, line in enumerate(read_text(root / rel).split("\n")):
            for m in re.finditer(r"\{\{[A-Z0-9_]+\}\}", line):
                errors.append(f"{rel}:{i + 1} unfilled placeholder {m.group(0)}")

    for rel in files:
        text = strip_code(read_text(root / rel))
        for m in re.finditer(r"\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)", text):
            target = m.group(1)
            if re.match(
                r"^[a-z][a-z0-9+.-]*:", target, re.IGNORECASE
            ) or target.startswith("#"):
                continue
            path = unquote(target.split("#")[0])
            if path and not ((root / rel).parent / path).exists():
                errors.append(f"{rel}: broken link {target}")

    def check_adapter(adapter: str) -> None:
        text = read_text(root / adapter)
        if "AGENTS.md" not in text:
            errors.append(f"{adapter} does not point to AGENTS.md")
        if line_count(text) > ADAPTER_MAX_LINES:
            errors.append(
                f"{adapter} has {line_count(text)} lines (limit {ADAPTER_MAX_LINES}): "
                "an adapter only points to AGENTS.md"
            )

    for harness in config["harnesses"]:
        if harness in ADAPTERS:
            for adapter in ADAPTERS[harness]:
                if not (root / adapter).exists():
                    errors.append(f"{harness}: adapter {adapter} is missing")
                else:
                    check_adapter(adapter)
        elif harness not in NATIVE and harness not in RENDERERS:
            warnings.append(
                f'unknown harness "{harness}" in .agents/config.json: nothing checked for it'
            )
    if (root / ".cursor" / "rules" / "agents.mdc").exists():
        check_adapter(".cursor/rules/agents.mdc")

    for file in agent_sources(root):
        meta, _ = parse_frontmatter(read_text(root / ".agents" / "agents" / file))
        where = f".agents/agents/{file}"
        if meta.get("name") != file[:-3]:
            errors.append(f'{where}: name must be "{file[:-3]}"')
        if not meta.get("description"):
            errors.append(f"{where}: description missing")
        if meta.get("tier") and meta["tier"] not in TIERS:
            errors.append(f"{where}: tier must be {' or '.join(TIERS)}")
        for tool in list_of(meta.get("tools")):
            if tool not in NEUTRAL_TOOLS:
                errors.append(
                    f'{where}: unknown tool "{tool}" (use {", ".join(NEUTRAL_TOOLS)})'
                )
    for skill in skill_sources(root):
        path = root / ".agents" / "skills" / skill / "SKILL.md"
        if not path.exists():
            errors.append(f".agents/skills/{skill}: SKILL.md missing")
            continue
        meta, _ = parse_frontmatter(read_text(path))
        if meta.get("name") != skill:
            errors.append(f'.agents/skills/{skill}/SKILL.md: name must be "{skill}"')
        if not meta.get("description"):
            errors.append(f".agents/skills/{skill}/SKILL.md: description missing")

    expected, stale = plan(root, config)
    for rel, text in expected.items():
        path = root / rel
        if not path.exists():
            errors.append(f"{rel} not generated: run sync")
        elif read_text(path) != text:
            errors.append(
                f"{rel} differs from its source in .agents/: edit the source, run sync"
            )
    for rel in stale:
        errors.append(f"{rel} is generated but its source is gone: run sync")

    gitignore = root / ".gitignore"
    if not gitignore.exists() or not re.search(
        r"^/?\.agents/board/?\s*$", read_text(gitignore), re.MULTILINE
    ):
        errors.append(".gitignore does not ignore .agents/board/")

    for w in warnings:
        print(f"warning: {w}")
    for e in errors:
        print(f"error: {e}")
    print(f"check: {len(errors)} problem(s)" if errors else "check: ok")
    return 1 if errors else 0


# ---------- codemap ----------


def summary(text: str) -> str:
    """First sentence of the comment or docstring at the top of a source file, if any."""
    lines = text.lstrip("﻿").split("\n")
    while lines and (lines[0].strip() == "" or lines[0].startswith("#!")):
        lines.pop(0)
    head = "\n".join(lines).lstrip()
    comment = ""
    doc = re.match(r"^(?:[rRuU]?)(\"\"\"|''')([\s\S]*?)\1", head)
    if doc:
        comment = doc.group(2)
    elif head.startswith("/*"):
        end = head.find("*/")
        comment = re.sub(
            r"^\s*\*+ ?", " ", head[2 : end if end >= 0 else None], flags=re.MULTILINE
        )
    else:
        prefix = re.match(r"^(//[/!]?|#|--)", head)
        if prefix:
            taken = []
            for line in head.split("\n"):
                t = line.lstrip()
                if not t.startswith(prefix.group(0)):
                    break
                taken.append(t[len(prefix.group(0)) :])
            comment = " ".join(taken)
    flat = re.sub(r"\s+", " ", comment).strip()
    if not flat:
        return ""
    m = re.match(r"^.*?\.(\s|$)", flat)
    sentence = m.group(0).strip() if m else flat
    return (
        f"{sentence[: SUMMARY_MAX - 1]}…" if len(sentence) > SUMMARY_MAX else sentence
    )


def line_count(text: str) -> int:
    """Lines as `wc -l` would count them, plus a last line without a final newline."""
    if not text:
        return 0
    return len(text.split("\n")) - (1 if text.endswith("\n") else 0)


def split_rel(rel: str) -> tuple[str, str]:
    cut = rel.rfind("/")
    return (".", rel) if cut < 0 else (rel[:cut], rel[cut + 1 :])


def codemap(root: Path, config: dict, out: str | None) -> int:
    exts = config["codemap"]["extensions"]
    rels = {
        rel_posix(p, root)
        for d in config["codemap"]["sourceDirs"]
        for p in walk(root / d, lambda n: any(n.endswith(e) for e in exts))
    }
    by_folder: dict[str, list[str]] = {}
    for rel in sorted(rels, key=split_rel):
        text = read_text(root / rel)
        folder, name = split_rel(rel)
        entry = f"- `{name}` ({line_count(text)}) {summary(text)}".rstrip()
        by_folder.setdefault(folder, []).append(entry)
    parts = [
        "# Code map (generated by `agents codemap`, do not edit)",
        "",
        "Line count in brackets, then the first sentence of the file's leading comment.",
    ]
    for folder, entries in by_folder.items():
        parts += ["", f"## {folder}/", "", *entries]
    text = "\n".join([*parts, ""])
    if out:
        write_text(Path(out), text)
        print(f"code map written to {out}", file=sys.stderr)
    else:
        sys.stdout.buffer.write(text.encode("utf-8"))
    return 0


# ---------- worktrees and board ----------


def expand(base: Path, pattern: str) -> list[str]:
    """Expands a relative path whose segments may be `*` into the existing paths under base."""
    current = [""]
    for part in pattern.split("/"):
        nxt: list[str] = []
        for prefix in current:
            if part != "*":
                if (base / prefix / part).exists():
                    nxt.append(f"{prefix}/{part}" if prefix else part)
                continue
            directory = base / prefix
            if directory.is_dir():
                nxt += [
                    f"{prefix}/{n.name}" if prefix else n.name
                    for n in sorted(directory.iterdir())
                    if n.is_dir()
                ]
        current = nxt
    return current


def worktree_setup(root: Path, config: dict, force: bool) -> int:
    main = main_checkout(root)
    if main == root:
        print(
            "This is the main checkout: run worktree-setup from a worktree.",
            file=sys.stderr,
        )
        return 1
    for pattern in config["worktree"]["copy"]:
        found = expand(main, pattern)
        if not found:
            print(f"skipped {pattern}: not in the main checkout")
        for rel in found:
            src, dst = main / rel, root / rel
            if dst.exists() and not force:
                print(f"kept {rel}: already there (--force to recopy)")
                continue
            started = time.time()
            if src.is_dir():
                shutil.copytree(src, dst, dirs_exist_ok=True, symlinks=False)
            else:
                dst.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, dst)
            print(f"copied {rel} in {time.time() - started:.1f} s")
    print(f"board: {board_dir(root)} — add your session block to sessions.md")
    return 0


BOARD_README = """# Board — coordination of parallel sessions

Git-ignored working memory shared by every worktree of this machine (always this copy, in the
main checkout). Rules: docs/agents/parallel-work.md.

- `sessions.md` — who works on what (one block per session).
- `findings/<topic>.md` — reusable knowledge: short, dated, with paths.
- `claims/<slug>/owner` — hot-spot claims, made with `claim` (atomic mkdir).
"""
BOARD_SESSIONS = """# Sessions

One block per active session: add yours at start, keep it current, mark it done when the
PR/MR is open.

<!--
## <session name> (<id>)
- Task: …
- Branch / worktree: feat/… · path
- Owns: folders/files
- Claimed hot spots: …
- Ports: …
- State: working | PR/MR open (link) | done
-->
"""


def board_dir(root: Path) -> Path:
    """The board of the main checkout, created on first use (it is git-ignored, so clones lack it)."""
    directory = main_checkout(root) / ".agents" / "board"
    for sub in ("findings", "claims"):
        (directory / sub).mkdir(parents=True, exist_ok=True)
    for name, text in (("README.md", BOARD_README), ("sessions.md", BOARD_SESSIONS)):
        if not (directory / name).exists():
            write_text(directory / name, text)
    return directory


def claim(root: Path, slug: str | None, owner: str | None) -> int:
    if not slug or not re.match(r"^[a-z0-9][a-z0-9._-]*$", slug) or not owner:
        print("usage: claim <slug: a-z 0-9 . _ -> <owner>", file=sys.stderr)
        return 2
    claims = board_dir(root) / "claims"
    try:
        (claims / slug).mkdir()
    except FileExistsError:
        owner_file = claims / slug / "owner"
        taken = (
            read_text(owner_file).strip() if owner_file.exists() else "owner unknown"
        )
        print(f"taken: {taken}", file=sys.stderr)
        return 1
    stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    write_text(claims / slug / "owner", f"{owner} {stamp}\n")
    print(f"claimed {slug} for {owner}")
    return 0


def release(root: Path, slug: str | None, owner: str | None) -> int:
    """Free a hot spot, only for the owner that claimed it: another session's claim is never released."""
    if not slug or not owner:
        print("usage: release <slug> <owner>", file=sys.stderr)
        return 2
    directory = board_dir(root) / "claims" / slug
    if not directory.exists():
        print(f"not claimed: {slug}", file=sys.stderr)
        return 1
    owner_file = directory / "owner"
    held = read_text(owner_file).split() if owner_file.exists() else []
    holder = held[0] if held else "an unknown owner"
    if holder != owner:
        print(f"not released: {slug} is held by {holder}; ask that session, or remove {directory} by hand once it is done", file=sys.stderr)
        return 1
    shutil.rmtree(directory, ignore_errors=True)
    print(f"released {slug}")
    return 0


def board(root: Path) -> int:
    directory = board_dir(root)
    print(f"board: {directory}")
    live = re.sub(r"<!--[\s\S]*?-->", "", read_text(directory / "sessions.md"))
    heads = [line[3:] for line in live.split("\n") if line.startswith("## ")]
    print(f"sessions: {'; '.join(heads) if heads else 'none'}")
    claims = directory / "claims"
    taken = sorted(p.name for p in claims.iterdir())
    print(f"claims: {'' if taken else 'none'}")
    for slug in taken:
        owner_file = claims / slug / "owner"
        print(
            f"  {slug}: {read_text(owner_file).strip() if owner_file.exists() else 'owner unknown'}"
        )
    return 0


# ---------- retro ----------

DAY_S = 86_400


def today() -> float:
    """Now as a UTC timestamp, overridable with AGENTS_TODAY=YYYY-MM-DD (tests, replays)."""
    fixed = os.environ.get("AGENTS_TODAY")
    if fixed:
        return calendar.timegm(time.strptime(fixed, "%Y-%m-%d"))
    return time.time()


def retro(root: Path, config: dict) -> int:
    """Mechanical signals for the retrospective; it prints suggestions and never edits anything."""
    suggestions: list[str] = []
    now = today()

    log = (
        git(["log", "-n", "50", "--no-merges", "--name-only", "--format="], root) or ""
    )
    counts: dict[str, int] = {}
    for line in log.split("\n"):
        file = line.strip()
        if file:
            counts[file] = counts.get(file, 0) + 1
    hot_spot_docs = config["codemap"]["hotSpotDocs"]
    codemap_text = "\n".join(
        read_text(root / doc) if (root / doc).exists() else "" for doc in hot_spot_docs
    )
    hot = [
        (file, n)
        for file, n in counts.items()
        if n >= 5 and (root / file).exists() and file not in codemap_text
    ]
    for file, n in sorted(hot, key=lambda item: (-item[1], item[0]))[:5]:
        suggestions.append(
            f"hot-spot candidate: {file} (changed in {n} of the last 50 commits, "
            f"not in {', '.join(hot_spot_docs)})"
        )

    agents_md = root / "AGENTS.md"
    if agents_md.exists():
        lines = line_count(read_text(agents_md))
        if lines > config["agentsMdMaxLines"] * 0.9:
            suggestions.append(
                f"AGENTS.md has {lines} of {config['agentsMdMaxLines']} lines: "
                "move details down a level"
            )

    lessons = root / "docs" / "agents" / "lessons.md"
    if lessons.exists():
        for entry in re.split(r"^## ", read_text(lessons), flags=re.MULTILINE)[1:]:
            head = re.match(r"^(\d{4}-\d{2}-\d{2})\s*[—-]\s*(.*)", entry)
            if not head or not re.search(
                r"\*\*Promoted to:\*\*\s*not yet", entry, re.IGNORECASE
            ):
                continue
            written = calendar.timegm(time.strptime(head.group(1), "%Y-%m-%d"))
            age = int((now - written) // DAY_S)
            if age > 14:
                suggestions.append(
                    f'lesson "{head.group(2).strip()}" ({head.group(1)}) not promoted after '
                    f"{age} days: promote it or mark it as kept"
                )

    findings = main_checkout(root) / ".agents" / "board" / "findings"
    if findings.exists():
        for path in sorted(findings.iterdir(), key=lambda p: p.name):
            if path.name == "README.md":
                continue
            age = int((now - path.stat().st_mtime) // DAY_S)
            if age > 30:
                suggestions.append(
                    f"finding {path.name} untouched for {age} days: "
                    "move what lasts into docs/, delete the rest"
                )

    for s in suggestions:
        print(f"suggestion: {s}")
    if suggestions:
        print(
            f"retro: {len(suggestions)} suggestion(s) — apply at most two, via the retrospective skill"
        )
    else:
        print("retro: nothing to change")
    return 0


# ---------- main ----------

USAGE = "usage: agents <check|sync|codemap [--out FILE]|worktree-setup [--force]|retro|claim SLUG OWNER|release SLUG OWNER|board>"


def main(argv: list[str]) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
        sys.stderr.reconfigure(encoding="utf-8", newline="\n")
    command, args = (argv[0], argv[1:]) if argv else ("", [])
    root = repo_root()
    warnings: list[str] = []
    if command == "check":
        return check(root, load_config(root, warnings), warnings)
    if command == "sync":
        return sync(root, load_config(root, warnings))
    if command == "codemap":
        out = (
            args[args.index("--out") + 1]
            if "--out" in args and args.index("--out") + 1 < len(args)
            else None
        )
        return codemap(root, load_config(root, warnings), out)
    if command == "worktree-setup":
        return worktree_setup(root, load_config(root, warnings), "--force" in args)
    if command == "claim":
        return claim(
            root, args[0] if args else None, args[1] if len(args) > 1 else None
        )
    if command == "release":
        return release(root, args[0] if args else None, args[1] if len(args) > 1 else None)
    if command == "retro":
        return retro(root, load_config(root, warnings))
    if command == "board":
        return board(root)
    print(USAGE, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
