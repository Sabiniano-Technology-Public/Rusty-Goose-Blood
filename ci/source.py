"""Guard against unintended files entering a release checkout."""
from pathlib import Path
import re
import subprocess
import sys

EXECUTABLES = {
    "examples/bench/python/judge.py",
    "examples/bench/run.sh",
    "examples/dataflow/check.sh",
}

def check():
    entries = subprocess.check_output(["git", "ls-files", "-z", "-s"]).decode().strip("\0").split("\0")
    allowed = {line[2:] for line in Path(".gitignore").read_text().splitlines()
               if line.startswith("!/") and not line.endswith("/")}
    actual = set()
    for item in entries:
        mode, name = item.split("\t", 1)
        expected = "100755" if name in EXECUTABLES else "100644"
        if mode.split()[0] != expected or name not in allowed:
            sys.exit("Unexpected file or mode. Review the source list.")
        actual.add(name)
        if name.endswith(".png"):
            continue
        contents = Path(name).read_text(encoding="utf-8")
        if re.search(r"-----BEGIN [A-Z ]*PRIVATE KEY-----|github_pat_[A-Za-z0-9_]{30,}|gh[pousr]_[A-Za-z0-9]{20,}|https?://[^/\s]+:[^/\s]+@", contents):
            sys.exit("Remove sensitive data before distribution.")
    if actual != allowed:
        sys.exit("Source list differs from checkout.")
    if {n for n in actual if n.startswith(".github/workflows/")} != {".github/workflows/verify.yml"}:
        sys.exit("Review workflow inventory.")
    selectors = re.findall(r"^\s*runs-on:\s*(.+)$", Path(".github/workflows/verify.yml").read_text(), re.M)
    if selectors != ["[self-hosted, Linux, X64]"]:
        sys.exit("Check runner configuration.")
    print(f"Source list checked, {len(actual)} files.")

if __name__ == "__main__":
    check()
