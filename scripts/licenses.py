"""Licences of the crates inside the programs: checks that each one is allowed, and writes their texts in one file.

Python 3.9+ standard library and cargo only. The same file is in vst3-list and wav2flac: change both.
Usage: python scripts/licenses.py [FILE]    without FILE it only checks
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Licences that let us publish the programs under MIT, as long as their texts go with them. Add one only after reading it.
ALLOWED = {
    "Apache-2.0",
    "BSD-3-Clause",
    "BSL-1.0",
    "ISC",
    "MIT",
    "MPL-2.0",
    "OFL-1.1",  # fonts of egui
    "Ubuntu-font-1.0",  # fonts of egui
    "Unicode-3.0",
    "Zlib",
}
# Licences that also ask to say where the source code is.
SOURCE_REQUIRED = {"MPL-2.0"}

# What scripts/package.sh builds: crates of other systems are not in the programs.
TARGETS = [
    "x86_64-pc-windows-msvc",
    "x86_64-pc-windows-gnu",
    "x86_64-unknown-linux-musl",
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "aarch64-unknown-linux-gnu",
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
]

LICENSE_NAME = re.compile(r"licen[sc]e|copying", re.IGNORECASE)
NOTICE_NAME = re.compile(r"copyright|notice", re.IGNORECASE)  # published too, but not a licence by itself
NOT_TEXTS = {".rs", ".a"}  # code and libraries with such a name
# A model still to be filled in is not the notice of anybody.
TEMPLATE = re.compile(r"<year>|<copyright holders?>|\[year\] \[fullname\]", re.IGNORECASE)


def words(expression: str) -> list[str]:
    """Pieces of an SPDX expression; the old "MIT/Apache-2.0" means OR.

    >>> words("(MIT/ISC) AND Zlib")
    ['(', 'MIT', 'OR', 'ISC', ')', 'AND', 'Zlib']
    """
    return re.findall(r"[()]|[^\s()]+", expression.replace("/", " OR "))


def is_allowed(expression: str) -> bool:
    """Whether the allowed licences are enough to satisfy an SPDX expression.

    >>> [is_allowed(e) for e in ("MIT", "GPL-3.0-only", "MIT OR GPL-3.0-only", "MIT AND GPL-3.0-only")]
    [True, False, True, False]
    >>> is_allowed("(MIT OR Apache-2.0) AND OFL-1.1"), is_allowed("GPL-3.0-only/MIT"), is_allowed("(MIT OR ISC) AND X")
    (True, True, False)
    >>> is_allowed("MIT OR GPL-3.0-only AND X"), is_allowed("Apache-2.0 WITH LLVM-exception")
    (True, False)
    >>> is_allowed("MIT OR")
    Traceback (most recent call last):
    ValueError: not an SPDX expression: MIT OR
    """
    rest = words(expression)

    def one() -> bool:
        word = rest.pop(0) if rest else ")"
        if word == "(":
            result = any_of()
            if not rest or rest.pop(0) != ")":
                raise ValueError(f"not an SPDX expression: {expression}")
            return result
        if word in {")", "AND", "OR", "WITH"}:
            raise ValueError(f"not an SPDX expression: {expression}")
        if rest[:1] == ["WITH"]:  # an exception changes the licence: it needs its own entry
            word = " ".join([word, *rest[:2]])
            del rest[:2]
        return word in ALLOWED

    def all_of() -> bool:
        results = [one()]
        while rest[:1] == ["AND"]:
            rest.pop(0)
            results.append(one())
        return all(results)

    def any_of() -> bool:
        results = [all_of()]
        while rest[:1] == ["OR"]:
            rest.pop(0)
            results.append(all_of())
        return any(results)

    result = any_of()
    if rest:
        raise ValueError(f"not an SPDX expression: {expression}")
    return result


def is_from(repository: str, project: str) -> bool:
    """Whether the repository of a crate is the one of a file in licenses/.

    >>> [is_from(r, "https://x.org/egui") for r in ("https://x.org/egui.git", "https://x.org/egui/tree/a", "https://x.org/egui2")]
    [True, True, False]
    """
    return re.fullmatch(re.escape(project) + r"(\.git)?(/.*)?", repository) is not None


def read_metadata() -> dict:
    command = ["cargo", "metadata", "--locked", "--format-version", "1"]
    for target in TARGETS:
        command += ["--filter-platform", target]
    return json.loads(subprocess.run(command, cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout)


def shipped(metadata: dict) -> list[dict]:
    """The crates that end up in the programs: not ours, nor those used only to build or to test."""
    nodes = {node["id"]: node for node in metadata["resolve"]["nodes"]}
    root = metadata["resolve"]["root"]
    found, waiting = set(), [root]
    while waiting:
        crate = waiting.pop()
        if crate not in found:
            found.add(crate)
            waiting += [d["pkg"] for d in nodes[crate]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    crates = [p for p in metadata["packages"] if p["id"] in found - {root}]
    return sorted(crates, key=lambda p: (p["name"], p["version"]))


def is_own_license(file: Path, folder: Path) -> bool:
    """Whether a file holds the licence of the crate itself, not a bare notice or the licence of a part of it.

    >>> crate = Path("crate")
    >>> [is_own_license(crate / f, crate) for f in ("LICENSE-MIT", "UNLICENSE", "COPYING", "LICENSES/MIT.txt")]
    [True, True, True, True]
    >>> [is_own_license(crate / f, crate) for f in ("COPYRIGHT", "NOTICE", "fonts/LICENSE.txt")]
    [False, False, False]
    """
    return file.parent == folder / "LICENSES" or (file.parent == folder and bool(LICENSE_NAME.search(file.name)))


def is_collected(file: Path, folder: Path) -> bool:
    if file.suffix in NOT_TEXTS or not file.is_file():
        return False
    # fonts keep their licence in a text file next to them, sometimes with the name of the font
    beside_font = file.suffix == ".txt" and any(file.parent.glob("*.[to]tf"))
    named = bool(LICENSE_NAME.search(file.name) or NOTICE_NAME.search(file.name))
    return beside_font or "LICENSES" in file.relative_to(folder).parts[:-1] or named


def texts_of(crate: dict, collected: dict[Path, str]) -> tuple[list[str], set[Path]]:
    """The licence texts of a crate, and the files of licenses/ used for it. No text for the crate itself is an error."""
    folder = Path(crate["manifest_path"]).parent
    texts, complete = [], False
    for file in sorted(folder.rglob("*")):
        if is_collected(file, folder):
            text = file.read_text(encoding="utf-8-sig").strip()
            if text and not TEMPLATE.search(text):
                texts.append(text)
                complete = complete or is_own_license(file, folder)
    used = {f for f, project in collected.items() if is_from(crate["repository"] or "", project)}
    texts += [file.read_text(encoding="utf-8").strip() for file in sorted(used)]
    if not complete and not used:
        raise ValueError(
            f"{crate['name']} {crate['version']} has no licence text: add it to licenses/ from {crate['repository']}"
        )
    return texts, used


def collected_texts() -> dict[Path, str]:
    """Texts that the crates forgot to include, each with the project it belongs to in its first line."""
    result = {}
    for file in sorted((ROOT / "licenses").glob("*.txt")):
        first = file.read_text(encoding="utf-8").split("\n", 1)[0]
        if not first.startswith("Project: "):
            raise ValueError(f"{file}: the first line must be 'Project: <address of the repository>'")
        result[file] = first[len("Project: ") :]
    return result


def document(crates: list[dict], texts: dict[str, list[str]]) -> str:
    """The file to publish. Equal texts, whatever their line breaks, appear once."""
    numbers: dict[str, int] = {}
    bodies: list[str] = []
    rows, sources = [], []
    for crate in crates:
        label = f"{crate['name']} {crate['version']}"
        mine = []
        for text in texts[crate["id"]]:
            key = " ".join(text.split())
            if key not in numbers:
                bodies.append(text)
                numbers[key] = len(bodies)
            mine.append(numbers[key])
        address = f"https://crates.io/crates/{crate['name']}/{crate['version']}"
        shown = ", ".join(str(n) for n in sorted(set(mine)))
        rows.append(f"{label}\n    licence: {crate['license']}\n    source: {address}\n    texts: {shown}")
        if SOURCE_REQUIRED & set(words(crate["license"])):
            sources.append(f"{label} ({crate['license']}), used without changes: {address}\n    {crate['repository']}")
    line = "=" * 80
    parts = [
        "Third-party Rust crates and fonts inside these programs, with their licences.\n"
        "Not listed: the Rust standard library, and the C libraries of the system it is built with (musl, MinGW).\n"
        "Written by scripts/licenses.py."
    ]
    if sources:
        parts.append("SOURCE CODE\n\nThe licence of these parts asks to say where their source code is:\n\n" + "\n".join(sources))
    parts.append("PARTS\n\n" + "\n".join(rows))
    parts += [f"TEXT {number}\n\n{body}" for number, body in enumerate(bodies, 1)]
    return f"\n\n{line}\n".join(parts) + "\n"


def main(arguments: list[str]) -> int:
    if len(arguments) > 1 or any(a.startswith("-") for a in arguments):
        print(__doc__, file=sys.stderr)
        return 2
    metadata = read_metadata()
    problems = []
    # also what only builds or tests: nothing with an unknown licence comes in unnoticed
    for crate in metadata["packages"]:
        try:
            if not is_allowed(crate["license"] or ""):
                problems.append(f"{crate['name']} {crate['version']}: licence not allowed: {crate['license']}")
        except ValueError as error:
            problems.append(f"{crate['name']} {crate['version']}: {error}")
    crates, collected = shipped(metadata), collected_texts()
    texts, used = {}, set()
    for crate in crates:
        try:
            texts[crate["id"]], files = texts_of(crate, collected)
            used |= files
        except ValueError as error:
            problems.append(str(error))
    problems += [f"{file.relative_to(ROOT)}: no crate needs it, remove it" for file in sorted(set(collected) - used)]
    if problems:
        print("licences:", *problems, sep="\n  ", file=sys.stderr)
        return 1
    if arguments:
        output = Path(arguments[0])
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(document(crates, texts).encode("utf-8"))
    print(f"licences: {len(crates)} crates, all allowed and with their texts")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
