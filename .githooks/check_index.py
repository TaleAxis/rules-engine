"""Check index blobs as data using only the tools selected at installation."""
import os
from pathlib import Path
import runpy
import subprocess
import sys

TRUSTED = Path(__file__).resolve().parent
issues = runpy.run_path(str(TRUSTED / "test_source.py"))["issues"]
git = (TRUSTED / "git").read_text(encoding="utf-8").strip()
rustfmt = (TRUSTED / "rustfmt").read_text(encoding="utf-8").strip()


def check():
    entries = subprocess.check_output([git, "ls-files", "--stage", "-z", "--", "*.rs"])
    for entry in entries.split(b"\0"):
        if not entry:
            continue
        meta, name = entry.split(b"\t", 1)
        mode, oid, stage = meta.split()
        path = Path(os.fsdecode(name))
        if mode not in (b"100644", b"100755") or stage != b"0":
            raise SystemExit(f"Expected regular Rust file: {path}")
        source = subprocess.check_output([git, "cat-file", "blob", oid.decode("ascii")])
        formatted = subprocess.check_output(
            [rustfmt, "--config-path", "rustfmt.toml", "--emit", "stdout"],
            input=source, cwd=TRUSTED,
        )
        if formatted.replace(b"\r\n", b"\n") != source.replace(b"\r\n", b"\n"):
            yield f"{path}: run rustfmt and stage the formatted file"
        if path.parts[0] == "src" or (path.parts[0] == "crates" and path.parts[2:3] == ("src",)):
            for line, reason in issues(source.decode("utf-8")):
                yield f"{path}:{line}: {reason}"


if __name__ == "__main__":
    problems = list(check())
    if problems:
        sys.exit("\n".join(problems))
