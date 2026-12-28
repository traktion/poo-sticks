#!/usr/bin/env python3
"""Download the CC0 assets from Poly Haven listed below into assets/polyhaven."""
import hashlib, json, pathlib, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent / "assets" / "polyhaven"
MODELS = ["rock_moss_set_01", "rock_moss_set_02", "fern_02", "tree_stump_01", "dead_tree_trunk", "shrub_sorrel_01"]
# Only the textures are used from these; the meshes are far too dense for real time.
LEAF_SOURCES = ["tree_small_02", "fir_sapling", "island_tree_02"]
TEXTURES = ["pine_bark", "bark_brown_02", "forrest_ground_01", "forest_leaves_03", "ganges_river_pebbles", "mossy_rock", "mossy_stone_wall", "old_stone_wall"]
HDRIS = ["mossy_forest", "niederwihl_forest"]


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": "asset-fetch/1.0"})
    return urllib.request.urlopen(req, timeout=60).read()


def save(entry, path):
    path = path.resolve()
    if not path.is_relative_to(ROOT):
        raise SystemExit(f"refusing to write outside assets: {path}")
    if path.exists() and hashlib.md5(path.read_bytes()).hexdigest() == entry["md5"]:
        return
    data = get(entry["url"])
    if hashlib.md5(data).hexdigest() != entry["md5"]:
        raise SystemExit(f"checksum mismatch: {entry['url']}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    print(f"{len(data) / 1e6:6.2f} MB  {path.relative_to(ROOT)}")


def files(asset):
    return json.loads(get(f"https://api.polyhaven.com/files/{asset}"))


for a in MODELS + LEAF_SOURCES:
    g = files(a)["gltf"]["1k"]["gltf"]
    only_tex = a in LEAF_SOURCES
    if not only_tex:
        save(g, ROOT / a / f"{a}.gltf")
    for rel, e in g["include"].items():
        if not (only_tex and rel.endswith(".bin")):
            save(e, ROOT / a / rel)
for a in TEXTURES:
    f = files(a)
    for key, name in (("Diffuse", "diff"), ("nor_gl", "nor"), ("arm", "arm")):
        save(f[key]["1k"]["jpg"], ROOT / "textures" / f"{a}_{name}.jpg")
for a in HDRIS:
    save(files(a)["hdri"]["1k"]["hdr"], ROOT / "hdri" / f"{a}.hdr")

lines = ["# Poly Haven assets", "", "All files here are CC0 (public domain), from https://polyhaven.com.", ""]
lines += [f"- https://polyhaven.com/a/{a}" for a in MODELS + LEAF_SOURCES + TEXTURES + HDRIS]
(ROOT / "SOURCES.md").write_text("\n".join(lines) + "\n")
