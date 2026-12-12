"""Plan and run checks for this workspace. Requires Git and Python 3.11+."""

import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
SHA = re.compile(r"[a-fA-F0-9]{40}")


def git(*args):
    return subprocess.run(
        ["git", *args], cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False
    )


def revisions_available(base, head):
    """Fetch only the event base on a shallow runner. Never fetch arbitrary refs."""
    if not base or not head or base == head or set(base) <= {"0"}:
        return False
    if os.environ.get("GITHUB_ACTIONS") == "true":
        if not (SHA.fullmatch(base) and SHA.fullmatch(head)):
            return False
        if git("cat-file", "-e", f"{base}^{{commit}}").returncode:
            print("Fetching the comparison commit only.", flush=True)
            if git("fetch", "--no-tags", "--no-recurse-submodules", "--depth=1", "origin", base).returncode:
                return False
    return True


def changed_files(base, head):
    """NUL-delimited paths retain spaces and Unicode. A move selects both owners."""
    if not revisions_available(base, head):
        return None
    result = git("diff", "--no-renames", "--name-only", "-z", base, head, "--")
    if result.returncode:
        return None
    return [os.fsdecode(name) for name in result.stdout.split(b"\0") if name]


def member_dependencies(workspace, member, manifest):
    """Resolve direct, target-specific and inherited path dependencies."""
    for section in [manifest, *manifest.get("target", {}).values()]:
        for key in ("dependencies", "build-dependencies", "dev-dependencies"):
            for name, spec in section.get(key, {}).items():
                if not isinstance(spec, dict):
                    continue
                directory = ROOT / member
                if spec.get("workspace"):
                    directory = ROOT
                    spec = workspace.get("dependencies", {}).get(name)
                if isinstance(spec, dict) and "path" in spec:
                    yield (directory / spec["path"]).resolve()


WORKSPACE = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]
MEMBERS = {
    path: tomllib.loads((ROOT / path / "Cargo.toml").read_text(encoding="utf-8"))
    for path in WORKSPACE["members"]
}
CHANNEL = tomllib.loads((ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]


def owner(path):
    return max((m for m in MEMBERS if path.startswith(m + "/")), key=len, default=None)


def select(paths):
    """Skip only known documentation. New build inputs trigger full coverage."""
    changed = set()
    if paths is None:
        return "all", set(), set()
    for path in paths:
        member = owner(path)
        if member:
            changed.add(member)
        elif not (path in {"README.md", "AGENTS.md", "CHANGELOG.md", "LICENSE"}
                  or (path.startswith("docs/") and path.endswith(".md"))):
            return "all", set(), set()
    if not changed:
        return "none", set(), set()

    reverse = {ROOT / member: set() for member in MEMBERS}
    for member, manifest in MEMBERS.items():
        for target in member_dependencies(WORKSPACE, member, manifest):
            if target in reverse:
                reverse[target].add(member)
    tests = set(changed)
    pending = list(changed)
    while pending:
        for caller in reverse[ROOT / pending.pop()] - tests:
            tests.add(caller)
            pending.append(caller)

    def packages(dirs):
        return {MEMBERS[m]["package"]["name"] for m in dirs}

    return "subset", packages(changed), packages(tests)


def run(args):
    print("+", *args, flush=True)
    if os.getenv("CI_AFFECTED_DRY_RUN") != "1":
        subprocess.run(args, cwd=ROOT, check=True)


def check_format(paths):
    """Use stable rustfmt on the changed files only, even when a module moves."""
    files = []
    for path in paths or []:
        member = owner(path)
        source = ROOT / path
        if not member or source.suffix != ".rs" or not source.is_file() or source.is_symlink():
            continue
        if not source.resolve().is_relative_to(ROOT / member):
            raise ValueError(f"Rust file outside its crate: {path!r}")
        files.append(path)
    if files and os.getenv("GITHUB_ACTIONS") == "true":
        run(["rustup", "toolchain", "install", CHANNEL, "--profile", "minimal",
             "--component", "rustfmt", "--no-self-update"])
    for path in files:
        run(["rustup", "run", CHANNEL, "rustfmt", "--edition", WORKSPACE["package"]["edition"],
             "--check", "--config", "skip_children=true", path])


def detect():
    paths = changed_files(os.getenv("BASE_SHA"), os.getenv("HEAD_SHA"))
    mode, clippy, tests = select(paths)
    outputs = (f"channel={CHANNEL}\nmode={mode}\nclippy_crates={' '.join(sorted(clippy))}\n"
               f"test_crates={' '.join(sorted(tests))}\n")
    print(outputs, end="", flush=True)
    if output := os.getenv("GITHUB_OUTPUT"):
        with open(output, "a", encoding="utf-8") as file:
            file.write(outputs)
    check_format(paths)


def cargo(command):
    mode = os.getenv("MODE")
    names = os.getenv("CLIPPY_CRATES" if command == "clippy" else "TEST_CRATES", "").split()
    if mode == "none":
        return
    if mode == "all":
        targets = ["--workspace"]
    elif mode == "subset" and names:
        targets = [arg for name in names for arg in ("-p", name)]
    else:
        raise SystemExit("invalid affected-crate plan")
    flags = {
        "clippy": ["--all-targets", "--no-deps", "--", "-D", "warnings"],
        "test": [],
        "doc": ["--no-deps"],
    }
    run(["cargo", command, "--locked", "--all-features", *targets, *flags[command]])


def self_test():
    assert changed_files("", "HEAD") is None
    assert select(None)[0] == "all"
    assert select(["README.md", "docs/RUST.md", "AGENTS.md"])[0] == "none"
    for path in ["Cargo.lock", "scripts/ci_affected.py", "rust-toolchain.toml", "testdata/a.ncm",
                 "deleted/src/lib.rs", ".github/workflows/syntax-check.yml"]:
        assert select([path])[0] == "all"
    assert select(["ncmdump/src/lib.rs"]) == (
        "subset", {"ncmdump"}, {"ncmdump", "ncmdump-cli", "ncmdump-ffi"}
    )
    assert select(["netease-api/src/lib.rs", "bilibili-api/src/lib.rs"])[2] == {
        "ncmdump-cli", "netease-api", "bilibili-api"
    }
    assert select(["ncmdump-cli/native/login.m"])[1] == {"ncmdump-cli"}
    print("affected-crate selector self-test passed")


if __name__ == "__main__":
    command = sys.argv[1] if len(sys.argv) == 2 else ""
    if command == "self-test":
        self_test()
    elif command == "detect":
        detect()
    elif command in {"clippy", "test", "doc"}:
        cargo(command)
    else:
        raise SystemExit("usage: ci_affected.py {self-test|detect|clippy|test|doc}")
