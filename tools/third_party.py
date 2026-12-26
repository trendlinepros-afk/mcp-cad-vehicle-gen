#!/usr/bin/env python3
"""Write THIRD-PARTY-LICENSES.md: every Rust crate and npm package the
Windows app is built from, with its licence. Run from the repo root after
changing dependencies:  python3 tools/third_party.py

With --texts FILE it writes the licence texts instead: every LICENSE, COPYING
and NOTICE file those packages come with (equal texts once). The release
workflow puts that file in the installer."""
import json, subprocess, pathlib, sys

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"], cwd=root))
ours = set(meta["workspace_members"])
used = {n["id"] for n in meta["resolve"]["nodes"]}
crates = sorted(
    {(p["name"], p["version"], p.get("license") or "see its repository", p.get("repository") or "")
     for p in meta["packages"] if p["id"] in used and p["id"] not in ours})


def texts(out):
    """Every package's own licence files, equal texts listed once."""
    folders = [(f"{p['name']} {p['version']}", pathlib.Path(p["manifest_path"]).parent)
               for p in meta["packages"] if p["id"] in used and p["id"] not in ours]
    lock = json.loads((root / "app/package-lock.json").read_text())["packages"]
    folders += [(f"{path.split('node_modules/')[-1]} {p.get('version', '')} (npm)", root / "app" / path)
                for path, p in lock.items() if path and not p.get("dev")]
    by_text, without = {}, []
    for name, folder in sorted(folders):
        files = [f for f in sorted(folder.glob("*")) if f.is_file()
                 and f.name.lower().startswith(("licen", "copying", "notice", "copyright", "unlicense"))]
        for f in files:
            text = f.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            by_text.setdefault(text, []).append(name)
        if not files:
            without.append(name)
    rule = "\n\n" + "=" * 78 + "\n"
    parts = ["Licence texts of the software Vehicle Studio is built from. THIRD-PARTY-LICENSES.md lists the\n"
             "licence of each; these packages come without a text of their own: " + ", ".join(without)]
    parts += [", ".join(dict.fromkeys(names)) + "\n" + "-" * 78 + "\n" + text for text, names in by_text.items()]
    pathlib.Path(out).write_text(rule.join(parts) + "\n", "utf-8", newline="\n")
    print(len(folders), "packages,", len(by_text), "texts,", len(without), "without a text")


if len(sys.argv) == 3 and sys.argv[1] == "--texts":
    texts(sys.argv[2])
    sys.exit()

npm = []
lock = root / "app" / "package-lock.json"
if lock.is_file():
    for path, p in json.loads(lock.read_text())["packages"].items():
        if path and not p.get("dev") and "node_modules/" in path:
            npm.append((path.split("node_modules/")[-1], p.get("version", ""), p.get("license", "see its repository")))
out = ["# Third-party software", "",
       "Vehicle Studio is built from the open-source software listed here. Each is used under its own licence;",
       "the licence texts are in `THIRD-PARTY-LICENSE-TEXTS.txt` in the install folder.", "",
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
