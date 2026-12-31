"""Bake Kestrel's moving pieces. Run with Python 3 and Sculta 0.6.0.

One scene, in millimetres. Sculta writes metres, Y up. Recover the local
pivot of the cylinder before sharing the mesh with the animation system.
The game only needs lock.rs. No importer runs at load time.
"""
import argparse
import json
import math
from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
PARTS = ("drum", "inlay", "slide", "spur", "crest")
IRON = "DECK SHADE DUSK BLACK BLACK BLACK DUSK SHADE".split()
BRASS = "BRONZE HONEY BRONZE PATINA BLACK PATINA BRONZE BRONZE".split()
STEEL = "MIST EDGE SHADE DUSK BLACK BLACK DUSK DECK".split()


def ink(name, tri):
    a, b, c = tri
    u, v = [[t - s for t, s in zip(p, a)] for p in (b, c)]
    nx, ny, nz = [u[i-2] * v[i-1] - u[i-1] * v[i-2] for i in range(3)]
    length = math.hypot(nx, ny, nz)
    assert length and all(math.isfinite(x) for p in tri for x in p)
    side = round(math.atan2(-nx, ny) * 4 / math.pi) % 8
    if name == "drum":
        if abs(nz) > length * 0.99:
            return "PATINA" if nz < 0 else "BRONZE"
        if min(p[2] for p in tri) >= 18000:
            return "BRONZE" if nz > 0 else IRON[side]
        return BRASS[side] if abs(nz) < length * 0.1 else IRON[side]
    if name == "inlay":
        return "PATINA"
    if name == "crest":
        return "EDGE" if ny > length * 0.6 else "MIST" if nz > 0 else "DECK"
    if abs(nz) > length * 0.96:
        return "BLACK"
    return (STEEL if name == "spur" else IRON)[side]


def decode(path):
    raw = path.read_bytes()
    magic, version, total, size, kind = struct.unpack_from("<4sIII4s", raw)
    assert (magic, version, total, kind) == (b"glTF", 2, len(raw), b"JSON")
    doc = json.loads(raw[20:20+size])
    count, kind = struct.unpack_from("<I4s", raw, 20+size)
    binary = memoryview(raw)[28+size:]
    assert kind == b"BIN\0" and len(binary) == count

    def values(index):
        a = doc["accessors"][index]
        view = doc["bufferViews"][a["bufferView"]]
        assert view["buffer"] == 0 and "sparse" not in a
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        fmt = {("VEC3", 5126): "<3f", ("SCALAR", 5123): "<H",
               ("SCALAR", 5125): "<I"}[a["type"], a["componentType"]]
        step = view.get("byteStride", struct.calcsize(fmt))
        return [struct.unpack_from(fmt, binary, start + i * step) for i in range(a["count"])]

    parts = {}
    for node in doc["nodes"]:
        assert not {"matrix", "rotation", "scale", "translation"}.intersection(node)
        name = node["name"]
        assert name in PARTS and name not in parts
        prim, = doc["meshes"][node["mesh"]]["primitives"]
        assert prim.get("mode", 4) == 4
        points = values(prim["attributes"]["POSITION"])
        indices = [i for i, in values(prim["indices"])]
        lift = 19000 if name in ("inlay", "drum") else 0
        # Round once to a micron to weld duplicates at flat normal seams.
        pts = [(round(x*1e6), round(y*1e6)+lift, round(z*1e6)) for x, y, z in points]
        positions = sorted(set(pts))
        assert len(positions) <= 256 and len(indices) % 3 == 0
        faces = []
        for j in range(0, len(indices), 3):
            tri = [pts[i] for i in indices[j:j+3]]
            face = [positions.index(p) for p in tri]
            face = min(face[t:] + face[:t] for t in range(3))
            faces.append((face, ink(name, tri)))
        edges = [(v[i-1], v[i]) for v, _ in faces for i in range(3)]
        assert len(set(edges)) == len(edges) and set(edges) == {(b, a) for a, b in edges}
        parts[name] = (positions, sorted(faces))
    assert set(parts) == set(PARTS)
    return parts


def bake(executable, dest):
    scene = dest / "lock.glb"
    report = json.loads(subprocess.check_output([
        executable, "eval", "--strict", "--scene", "--json", "--no-fs",
        "--out", scene, ROOT / "lock.sculta",
    ]))
    assert report["ok"] and not report["boolean_approximate"]
    parts = decode(scene)
    lines = ["// Sculta source in lock.sculta. Regenerate with bake.py.", ""]
    for name in PARTS:
        v, f = parts[name]
        r = report["parts"][name]
        assert r["watertight"] and r["consistent_winding"] and r["tris"] == len(f)
        lines.extend(["#[rustfmt::skip]", f"fn cast_{name}() -> Geo {{", "    casting(&["])
        lines.extend(f"        {list(p)}," for p in v)
        lines.append("    ], &[")
        lines.extend(f"        ({face}, {pigment})," for face, pigment in f)
        lines.extend(["    ])", "}", ""])
    return "\n".join(lines)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--sculta", default="sculta")
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as work:
        source = bake(args.sculta, Path(work))
    target = ROOT / "lock.rs"
    if args.check:
        if source != target.read_text():
            raise SystemExit("lock.rs needs to be regenerated")
    else:
        target.write_text(source)
