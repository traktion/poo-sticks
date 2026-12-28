#!/usr/bin/env python3
"""Build the game's river from real survey data.

    python3 tools/build_course.py

Reads OpenStreetMap (the river's line, bridges, stepping stones, Hermitage; ODbL) and one sheet of the
OSNI 10 m terrain model (heights; Open Government Licence), and writes crates/sim/data/course.txt and
crates/sim/data/valley.txt. Downloads (about 5 MB) are kept in target/survey.
"""
import io, json, pathlib, urllib.parse, urllib.request, zipfile, zlib
from math import atan2, cos, exp, floor, hypot, pi, radians, sin, sqrt, tan

ROOT = pathlib.Path(__file__).resolve().parent.parent
CACHE = ROOT / "target" / "survey"
OUT = ROOT / "crates" / "sim" / "data"
AGENT = {"User-Agent": "course-builder/1.0"}

SHEETS = ("https://admin.opendatani.gov.uk/dataset/93fb6a92-f6eb-4f38-b6db-9ba5b880c02b/resource/"
          "653b468d-f582-4bca-88a7-66a5a4f2b289/download/osni_10m_dtm_sheets_251-293.zip")
SHEET = "Sheet255v4.txt"
SHIMNA = (327988971, 327988972, 331350573)  # consecutive ways, upstream to downstream
SPINKWEE = 327989333
FEATURES = {"Parnell's Bridge": 1451374305, "Footbridge": 106694977, "Stepping Stones": 11154566275, "Hermitage": None, "Old Bridge": 1177257027,
            "Foley's Bridge": 106695016, "Ivy Bridge": 106694947}
START, END = 494.0, 3405.0  # metres along the mapped river
STEP = 2.0
SMOOTH = 9.0  # metres; the map has a point about every 25 m
ORIGIN = (333640.0, 331980.0)  # Irish Grid position of the game's (0, 0)


def osm():
    path = CACHE / "osm.json"
    if not path.exists():
        ways = ",".join(str(i) for i in (*SHIMNA, SPINKWEE, *(v for k, v in FEATURES.items() if v and "ridge" in k)))
        q = (f"[out:json][timeout:60];(way(id:{ways});node({FEATURES['Stepping Stones']});"
             'way["name"="Hermitage"](54.21,-5.96,54.23,-5.93););out geom;')
        body = urllib.parse.urlencode({"data": q}).encode()
        req = urllib.request.Request("https://overpass-api.de/api/interpreter", body, AGENT)
        path.write_bytes(urllib.request.urlopen(req, timeout=90).read())
    return {e["id"]: e for e in json.loads(path.read_text())["elements"]}


class Remote(io.RawIOBase):
    """Reads parts of a file over HTTP, so that one sheet can be had without the whole 90 MB archive."""

    def __init__(self, url):
        self.url, self.p = url, 0
        req = urllib.request.Request(url, headers={**AGENT, "Range": "bytes=0-0"})
        self.n = int(urllib.request.urlopen(req, timeout=60).headers["Content-Range"].split("/")[1])

    def seekable(self): return True
    def readable(self): return True
    def tell(self): return self.p

    def seek(self, o, whence=0):
        self.p = o + (0, self.p, self.n)[whence]
        return self.p

    def read(self, k=-1):
        k = self.n - self.p if k < 0 else k
        if k == 0:
            return b""
        if k > 20_000_000:
            raise SystemExit("unexpectedly large read")
        req = urllib.request.Request(self.url, headers={**AGENT, "Range": f"bytes={self.p}-{self.p + k - 1}"})
        with urllib.request.urlopen(req, timeout=120) as r:
            if r.status != 206:
                raise SystemExit("the server no longer supports partial downloads")
            data = r.read()
        self.p += len(data)
        return data


def terrain():
    path = CACHE / SHEET
    if not path.exists():
        src = Remote(SHEETS)
        info = zipfile.ZipFile(src).getinfo(SHEET)
        src.seek(info.header_offset)
        raw = src.read(info.compress_size + 1000)
        off = 30 + int.from_bytes(raw[26:28], "little") + int.from_bytes(raw[28:30], "little")
        data = zlib.decompressobj(-15).decompress(raw[off:off + info.compress_size], info.file_size + 1)
        if zlib.crc32(data) != info.CRC:
            raise SystemExit("terrain sheet is damaged")
        path.write_bytes(data)
    cells = {}
    for line in path.open():
        p = line.replace(",", " ").split()
        if len(p) == 3:
            cells[int(float(p[0])) // 10, int(float(p[1])) // 10] = float(p[2])
    return cells


def irish_grid(lat, lon):
    """WGS84 to Irish Grid (TM65), by the published seven-parameter shift. Good to a metre or so."""
    p, l = radians(lat), radians(lon)
    a, b = 6378137.0, 6356752.3142
    e2 = 1 - b * b / a / a
    n = a / sqrt(1 - e2 * sin(p) ** 2)
    v = (n * cos(p) * cos(l) - 482.5, n * cos(p) * sin(l) + 130.6, n * (1 - e2) * sin(p) - 564.6)
    # The rotations are tiny, so the transpose is the inverse.
    k, (rx, ry, rz) = 1 / (1 + 8.15e-6), (radians(r / 3600) for r in (-1.042, -0.214, -0.631))
    x = k * (v[0] + rz * v[1] - ry * v[2])
    y = k * (-rz * v[0] + v[1] + rx * v[2])
    z = k * (ry * v[0] - rx * v[1] + v[2])
    a, b = 6377340.189, 6356034.447
    e2 = 1 - b * b / a / a
    q, p = hypot(x, y), 0.0
    p = atan2(z, q * (1 - e2))
    for _ in range(9):
        p = atan2(z + e2 * a / sqrt(1 - e2 * sin(p) ** 2) * sin(p), q)
    f, p0, d = 1.000035, radians(53.5), atan2(y, x) - radians(-8)
    n = (a - b) / (a + b)
    nu = a * f / sqrt(1 - e2 * sin(p) ** 2)
    rho = a * f * (1 - e2) / (1 - e2 * sin(p) ** 2) ** 1.5
    eta, t, u, w = nu / rho - 1, tan(p), p - p0, p + p0
    m = b * f * ((1 + n + 1.25 * n**2 + 1.25 * n**3) * u - (3 * n + 3 * n**2 + 2.625 * n**3) * sin(u) * cos(w)
                 + (1.875 * n**2 + 1.875 * n**3) * sin(2 * u) * cos(2 * w) - 35 / 24 * n**3 * sin(3 * u) * cos(3 * w))
    east = 200000 + nu * cos(p) * d + nu / 6 * cos(p) ** 3 * (nu / rho - t * t) * d**3
    north = (250000 + m + nu / 2 * sin(p) * cos(p) * d**2
             + nu / 24 * sin(p) * cos(p) ** 3 * (5 - t * t + 9 * eta) * d**4)
    return east, north


def resample(pts, step):
    out, carry = [pts[0]], 0.0
    for a, b in zip(pts, pts[1:]):
        n = hypot(b[0] - a[0], b[1] - a[1])
        while carry + n >= step:
            t = (step - carry) / n
            a = (a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]))
            n, carry = n * (1 - t), 0.0
            out.append(a)
        carry += n
    return out


def blur(values, sigma):
    r = int(3 * sigma)
    k = [exp(-0.5 * (i / sigma) ** 2) for i in range(-r, r + 1)]
    n = len(values)
    return [sum(k[j + r] * values[min(max(i + j, 0), n - 1)] for j in range(-r, r + 1)) / sum(k) for i in range(n)]


def downhill(values):
    """The closest profile that never rises (pool-adjacent-violators)."""
    blocks = []
    for v in values:
        blocks.append([v, 1])
        while len(blocks) > 1 and blocks[-2][0] < blocks[-1][0]:
            v2, n2 = blocks.pop()
            v1, n1 = blocks.pop()
            blocks.append([(v1 * n1 + v2 * n2) / (n1 + n2), n1 + n2])
    return [v for v, n in blocks for _ in range(n)]


def main():
    CACHE.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(parents=True, exist_ok=True)
    data, cells = osm(), terrain()

    def height(p):
        x, y = (p[0] - 5) / 10, (p[1] - 5) / 10
        i, j = floor(x), floor(y)
        u, v = x - i, y - j
        return ((cells[i, j] * (1 - u) + cells[i + 1, j] * u) * (1 - v)
                + (cells[i, j + 1] * (1 - u) + cells[i + 1, j + 1] * u) * v)

    def line(way):
        return [irish_grid(g["lat"], g["lon"]) for g in data[way]["geometry"]]

    raw = []
    for w in SHIMNA:
        raw += line(w)[1 if raw else 0:]
    fine = resample(raw, STEP)
    xs, ys = (blur([p[k] for p in fine], SMOOTH / STEP) for k in (0, 1))
    whole = list(zip(xs, ys))
    lag = max(hypot(a[0] - b[0], a[1] - b[1]) for a, b in list(zip(fine, whole))[int(START / STEP):int(END / STEP)])

    # The river lies in the lowest ground near the mapped line: the map and the terrain model can
    # disagree by a cell or two.
    floor_h = []
    for i, p in enumerate(whole):
        a, b = whole[max(i - 1, 0)], whole[min(i + 1, len(whole) - 1)]
        n = hypot(b[0] - a[0], b[1] - a[1])
        across = ((b[1] - a[1]) / n, -(b[0] - a[0]) / n)
        floor_h.append(min(height((p[0] + across[0] * o, p[1] + across[1] * o)) for o in range(-16, 17, 4)))
    water = blur(downhill(blur(floor_h, 12 / STEP)), 10 / STEP)
    a, b = int(START / STEP), int(END / STEP)
    path, water = whole[a:b + 1], water[a:b + 1]
    top = water[0]

    bends = []
    for p, q, r in zip(path, path[6:], path[12:]):
        turn = atan2(r[1] - q[1], r[0] - q[0]) - atan2(q[1] - p[1], q[0] - p[0])
        bends.append(abs((turn + pi) % (2 * pi) - pi) / 12.0)

    def place(p):
        """Distance downstream and to the right of the line."""
        i = min(range(1, len(path) - 1), key=lambda i: hypot(path[i][0] - p[0], path[i][1] - p[1]))
        s = sum(hypot(v[0] - u[0], v[1] - u[1]) for u, v in zip(path[:i], path[1:i + 1]))
        f = atan2(path[i + 1][1] - path[i - 1][1], path[i + 1][0] - path[i - 1][0])
        d = (p[0] - path[i][0], p[1] - path[i][1])
        return s + d[0] * cos(f) + d[1] * sin(f), d[0] * sin(f) - d[1] * cos(f)

    def local(p):  # x east, z south, as the game has it
        return p[0] - ORIGIN[0], ORIGIN[1] - p[1]

    text = ["# The Shimna in Tollymore Forest Park. Made by tools/build_course.py; do not edit.",
            "# Contains information from OpenStreetMap (openstreetmap.org/copyright), available under the",
            "# Open Database License (ODbL). Heights: contains public sector information licensed under the",
            "# Open Government Licence v3.0 (Land & Property Services, OSNI 10 m DTM).",
            f"# Metres. x is east and z is south of Irish Grid {ORIGIN[0]:.0f} {ORIGIN[1]:.0f}; y is above sea level less {top:.2f}."]
    text.append(f"datum {top:.2f}")
    for name, ident in FEATURES.items():
        e = data[ident] if ident else next(e for e in data.values() if e.get("tags", {}).get("name") == name)
        pts = [irish_grid(g["lat"], g["lon"]) for g in e.get("geometry", [e])]
        mid = (sum(p[0] for p in pts) / len(pts), sum(p[1] for p in pts) / len(pts))
        s, d = place(mid)
        text.append(f"feature {s:.1f} {d:.1f} {name}")
        print(f"  {name:16} s={s:7.1f}  d={d:5.1f}")
    # The last of the Spinkwee, from its mouth upstream.
    side = resample(line(SPINKWEE)[::-1], 4.0)[:16]
    side = list(zip(*(blur([p[k] for p in side], 1.0) for k in (0, 1))))
    text += ["side {:.2f} {:.2f}".format(*local(p)) for p in side]
    text += ["line {:.2f} {:.2f} {:.2f}".format(*local(p), h - top) for p, h in zip(path, water)]
    (OUT / "course.txt").write_text("\n".join(text) + "\n")

    margin = 130
    i0, i1 = (int(f(p[0] for p in path) + m) // 10 for f, m in ((min, -margin), (max, margin)))
    j0, j1 = (int(f(p[1] for p in path) + m) // 10 for f, m in ((min, -margin), (max, margin)))
    x0, z0 = local((i0 * 10 + 5, j1 * 10 + 5))
    rows = [text[0], *text[2:4], "# x and z of the first cell, cell size, columns, rows; then heights in centimetres, north row first.",
            f"{x0:.1f} {z0:.1f} 10 {i1 - i0 + 1} {j1 - j0 + 1}"]
    rows += [" ".join(str(round((cells[i, j] - top) * 100)) for i in range(i0, i1 + 1)) for j in range(j1, j0 - 1, -1)]
    rows[2] = "# Contains public sector information licensed under the"
    rows[1] = "# Terrain from the OSNI 10 m DTM, Land & Property Services."
    rows.insert(3, "# Open Government Licence v3.0.")
    (OUT / "valley.txt").write_text("\n".join(rows) + "\n")

    length = sum(hypot(q[0] - p[0], q[1] - p[1]) for p, q in zip(path, path[1:]))
    print(f"{length:.0f} m long, falling {top - water[-1]:.1f} m; tightest bend {1 / max(bends):.0f} m radius; "
          f"smoothing moved the line at most {lag:.1f} m")
    for k in range(0, len(path), 25):
        g = (water[k] - water[min(k + 25, len(path) - 1)]) / 50
        print(f"  {k * STEP:5.0f} m  height {water[k] - top:6.1f}  gradient {100 * g:4.1f}%")


main()
