"""Write THIRD-PARTY.txt: every library shipped in the app, with its licence texts.

Run from the repository root; needs cargo."""
import json, pathlib, subprocess, sys

meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--filter-platform", "x86_64-pc-windows-msvc"],
    capture_output=True, text=True, encoding="utf-8", check=True).stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

# What ships: everything the app and the connector link to, not build or test tools.
todo = [i for i, p in packages.items() if p["name"] in ("trancemakr-desktop", "trancemakr-bridge")]
assert len(todo) == 2, "the app or the connector was renamed"
shipped = set()
while todo:
    node = todo.pop()
    if node in shipped:
        continue
    shipped.add(node)
    todo += [d["pkg"] for d in nodes[node]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]

own = set(meta["workspace_members"])
listed, texts = [], {}
for package in sorted((packages[i] for i in shipped - own), key=lambda p: p["name"]):
    title = f'{package["name"]} {package["version"]}'
    listed.append(f'{title}: {package["license"] or "see its files"} {package["repository"] or ""}'.rstrip())
    folder = pathlib.Path(package["manifest_path"]).parent
    # LAME's own licence sits beside its source.
    for file in sorted([*folder.iterdir(), *folder.glob("lame-*/COPYING")]):
        if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            texts.setdefault(text, []).append(title)

out = ["TranceMakr includes these open-source libraries.", "",
       "MP3 files are made with LAME (LGPL), https://lame.sourceforge.io/, built from the",
       "source inside the mp3lame-sys crate listed below.", "", *listed]
for text, users in texts.items():
    out += ["", "=" * 72, "Applies to: " + ", ".join(users), "", text]
target = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else "packaging/THIRD-PARTY.txt")
target.write_text("\n".join(out) + "\n", encoding="utf-8")
print(f"{len(listed)} libraries, {len(texts)} licence texts -> {target}")
