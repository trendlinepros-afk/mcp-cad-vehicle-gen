#!/usr/bin/env python3
"""Write THIRD-PARTY-LICENSES.md: every Rust crate and npm package the
Windows app is built from, with its licence. Run from the repo root after
changing dependencies:  python3 tools/third_party.py"""
import json, subprocess, pathlib

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], cwd=root))
ours = set(meta["workspace_members"])
used = {n["id"] for n in meta["resolve"]["nodes"]}
crates = sorted(
    {(p["name"], p["version"], p.get("license") or "see its repository", p.get("repository") or "")
     for p in meta["packages"] if p["id"] in used and p["id"] not in ours})
npm = []
lock = root / "app" / "package-lock.json"
if lock.is_file():
    for path, p in json.loads(lock.read_text())["packages"].items():
        if path and not p.get("dev") and "node_modules/" in path:
            npm.append((path.split("node_modules/")[-1], p.get("version", ""), p.get("license", "see its repository")))
out = ["# Third-party software", "",
       "Vehicle Studio is built from the open-source software listed here. Each is used under its own licence;",
       "the licence texts are in each project's repository.", "",
       "## OpenCascade Technology (OCCT) 7.8",
       "",
       "The CAD kernel, used as separate DLLs (dynamically linked). Licensed under the GNU Lesser General Public",
       "License 2.1 with the Open CASCADE exception; both texts ship beside the app as `LICENSE_LGPL_21.txt` and",
       "`OCCT_LGPL_EXCEPTION.txt`. Source: https://github.com/Open-Cascade-SAS/OCCT (tag V7_8_1). You may replace",
       "the OCCT DLLs with your own build of the same version.", "",
       f"## Rust crates ({len(crates)})", "", "| Crate | Version | Licence |", "|---|---|---|"]
out += [f"| [{n}]({r}) | {v} | {l} |" if r else f"| {n} | {v} | {l} |" for n, v, l, r in crates]
out += ["", f"## npm packages in the app ({len(npm)})", "", "| Package | Version | Licence |", "|---|---|---|"]
out += [f"| {n} | {v} | {l} |" for n, v, l in sorted(set(npm))]
(root / "THIRD-PARTY-LICENSES.md").write_text("\n".join(out) + "\n")
print(len(crates), "crates,", len(set(npm)), "npm packages")
