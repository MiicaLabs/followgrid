"""Prints the licence texts of every Rust crate and npm package shipped in the macOS app.

Run from the repository root, after `pnpm install`. Fails if a package has neither a licence
text nor a declared licence.
"""

import json
import pathlib
import subprocess
import sys


def output(*command):
    return json.loads(subprocess.run(command, check=True, stdout=subprocess.PIPE).stdout)


def crates():
    metadata = output("cargo", "metadata", "--format-version", "1", "--locked",
                      "--filter-platform", "aarch64-apple-darwin")
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    queue = [p["id"] for p in packages.values() if p["name"] == "followgrid-desktop"]
    seen = set()
    while queue:
        crate = queue.pop()
        if crate in seen:
            continue
        seen.add(crate)
        # `kind` is null for a normal dependency; build and dev ones are not shipped.
        queue += [d["pkg"] for d in nodes[crate]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    for crate in seen:
        p = packages[crate]
        if p["source"]:
            yield p["name"], p["version"], p["license"], p["repository"], pathlib.Path(p["manifest_path"]).parent


def npm_packages():
    for licence, packages in output("pnpm", "--filter", "desktop...", "licenses", "list", "--prod", "--json").items():
        for p in packages:
            for version, path in zip(p["versions"], p["paths"]):
                yield p["name"], version, licence, p.get("homepage"), pathlib.Path(path)


def main():
    found = sorted([*crates(), *npm_packages()], key=lambda p: p[:2])
    names = {p[0] for p in found}
    assert {"tauri", "sherpa-onnx", "solid-js", "@tiptap/core"} <= names, "the package lists are incomplete"
    unknown = []
    for name, version, licence, home, folder in found:
        texts = sorted(f for f in folder.iterdir() if f.is_file()
                       and f.name.lower().startswith(("license", "licence", "copying", "notice", "unlicense")))
        if not texts and not licence:
            unknown.append(name)
        print("=" * 80, f"{name} {version}", f"Licence: {licence}", f"Source: {home}", "", sep="\n")
        for text in texts:
            print(text.read_text(errors="replace"))
    if unknown:
        sys.exit(f"No licence found for: {', '.join(unknown)}")


main()
