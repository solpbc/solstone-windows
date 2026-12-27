#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Check the local folder and vault sources, or compare both with Linux main."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess

VENDOR = Path(__file__).resolve().parents[1] / "vendor"
PIN = VENDOR / "folders.sha256"
PACKAGES = ("solstone-folder-sync", "solstone-vault")
HELP = """From the Windows repository, run python3 scripts/vendor-folders.py
to check both copies against the local pin offline. When changing either copy
or its Linux source, add --linux PATH to fetch and compare Linux main.
PATH is the solstone-linux checkout.
After the Linux changes land, add --linux PATH --refresh to update both
copies and the pin. Review the diff and run both checks again."""


def local_files():
    files = {}
    for package in PACKAGES:
        root = VENDOR / package / "src"
        if VENDOR.is_symlink() or root.parent.is_symlink() or root.is_symlink():
            raise ValueError(f"unexpected link at or above {root}")
        for path in root.rglob("*"):
            if path.is_symlink() or not (path.is_dir() or path.is_file()):
                raise ValueError(f"unexpected entry {path}")
            if path.is_file():
                files[path.relative_to(VENDOR)] = path.read_bytes()
        if Path(package, "src/lib.rs") not in files:
            raise ValueError(f"missing {root}/lib.rs")
    return files


def upstream(repo, pinned=None, pinned_files=None):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args])

    git("fetch", "origin", "refs/heads/main:refs/remotes/origin/main")
    rev = git("rev-parse", "--verify", "refs/remotes/origin/main^{commit}").decode().strip()
    if pinned and pinned != rev:
        git("merge-base", "--is-ancestor", pinned, rev)
        if sources(git, pinned) != pinned_files:
            raise ValueError(f"copies do not match Linux revision {pinned}")
    return rev, sources(git, rev)


def sources(git, rev):
    files = {}
    for package in PACKAGES:
        tree = f"{rev}:crates/{package}/src"
        for row in git("ls-tree", "-rz", tree).split(b"\0")[:-1]:
            meta, name = row.split(b"\t", 1)
            mode, kind, blob = meta.split()
            path = Path(package, "src", name.decode())
            if mode != b"100644" or kind != b"blob" or ".." in path.parts:
                raise ValueError(f"unexpected upstream entry {path}")
            files[path] = git("cat-file", "blob", blob)
        if Path(package, "src/lib.rs") not in files:
            raise ValueError(f"missing lib.rs in {tree}")
    return files


def manifest(rev, files):
    rows = [rev]
    for path, data in sorted(files.items()):
        rows.append(f"{hashlib.sha256(data).hexdigest()}  {path.as_posix()}")
    body = ("\n".join(rows) + "\n").encode()
    return body + hashlib.sha256(body).hexdigest().encode() + b"\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, epilog=HELP)
    parser.add_argument("--linux", type=Path, metavar="PATH")
    parser.add_argument("--refresh", action="store_true")
    args = parser.parse_args()
    if args.refresh and not args.linux:
        parser.error("--refresh requires --linux PATH")
    try:
        files = local_files()
        if PIN.is_symlink():
            raise ValueError(f"unexpected link {PIN}")
        if args.refresh:
            for path in [PIN, *(VENDOR / name for name in files)]:
                if path.exists() and path.stat().st_nlink > 1:
                    raise ValueError(f"refusing to overwrite a hard link: {path}")
            rev, source = upstream(args.linux)
            extra = files.keys() - source.keys()
            if extra:
                raise ValueError(f"review obsolete files before removing them: {sorted(extra)}")
            for name, data in source.items():
                path = VENDOR / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
            PIN.write_bytes(manifest(rev, source))
            files = local_files()
        pin = PIN.read_bytes()
        rev = pin.partition(b"\n")[0].decode()
        if not re.fullmatch("[0-9a-f]{40}", rev) or pin != manifest(rev, files):
            raise ValueError(f"local sources differ from {PIN}")
        if args.linux and not args.refresh:
            tip, source = upstream(args.linux, rev, files)
            if files != source:
                raise ValueError(f"pinned sources at {rev} differ from Linux main at {tip}")
            print(f"folder and vault sources match Linux main at {tip}")
        print(f"folder and vault sources match the pin at {rev}")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(f"{error}\n{HELP}")


if __name__ == "__main__":
    main()
