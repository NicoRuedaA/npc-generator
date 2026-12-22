"""Extract the body of Google's GNM Body v4.0 (Apache-2.0) that goes under the head.

    uv run --with numpy --with scipy python tools/build_body.py <gnm_body.npz>

The file is v4_0/gnm_body.npz of https://huggingface.co/google/gnm-v4. Its head
is the one of the generator with the vertices in another order; this finds which
is which and writes the rest of the body with the numbers of our head.

Output, little endian: "SFBODY01", the number of head vertices, of body vertices
and of triangles (u32), and
- per head vertex, x, y, z (f32, m) on the average body,
- per head vertex, how much of the generated head it keeps (u8, 0 to 255),
  padded to four bytes,
- per body vertex, x, y, z (f32, m),
- per vertex, head first, distance along the arm from the shoulder (f32, m;
  negative elsewhere) and height over the ground (f32, m),
- the triangles (u32) that join and make up the body. Body vertices are numbered
  after those of the head.
Everything is in the place of the generated head.
"""

import hashlib
import heapq
import json
import struct
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

DATA = Path(__file__).resolve().parents[1] / "crates"
SHA256 = "262c7a3ff1a3b28926b3b251324a58c465eace7a8d1950c9da28f41db3556353"
# Distance (m) from the seam over which the neck of the body becomes our own.
TRANSITION = 0.09


def read_head():
    """Vertices of the average head, and the triangles of its skin."""
    data = (DATA / "face-core/data/gnm-official-head-render.glb").read_bytes()
    size = struct.unpack("<I", data[12:16])[0]
    document, binary = json.loads(data[20 : 20 + size]), data[28 + size :]
    types = {5123: "<u2", 5125: "<u4", 5126: "<f4"}

    def values(index, width):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        kind = types[accessor["componentType"]]
        return np.frombuffer(binary, kind, accessor["count"] * width, start).reshape(-1, width)

    parts = document["meshes"][0]["primitives"]
    sources = [values(p["extras"]["sourceVertexIndicesAccessor"], 1).ravel().astype(int) for p in parts]
    head = np.full((max(s.max() for s in sources) + 1, 3), np.nan)
    for part, source in zip(parts, sources):
        head[source] = values(part["attributes"]["POSITION"], 3)
    assert not np.isnan(head).any()
    return head, sources[0][values(parts[0]["indices"], 1).ravel().astype(int)].reshape(-1, 3)


def match(head, skin, body, triangles, candidates):
    """Body vertex of every vertex of the head skin (-1 elsewhere) and the shift."""
    used = np.unique(skin)
    tree = cKDTree(body[candidates])
    # The faces are the same, so the top of the head gives the shift.
    top = used[head[used, 1] > 0.25]
    shift = body[candidates].max(0) - head[top].max(0)
    for _ in range(100):
        distance, near = tree.query(head[top] + shift)
        good = distance <= np.quantile(distance, 0.7)
        shift = shift + np.median(body[candidates][near[good]] - head[top][good] - shift, axis=0)
    distance, near = tree.query(head[used] + shift)
    found = np.full(len(head), -1)
    exact = distance < 1e-5
    found[used[exact]] = candidates[near[exact]]
    print(f"{exact.sum()} of {len(used)} vertices are in the same place")
    # The others follow from their neighbors, triangle by triangle.
    third = {}
    for a, b, c in triangles.tolist():
        third[a, b], third[b, c], third[c, a] = c, a, b
    pending = True
    while pending:
        pending = False
        for corners in skin.tolist():
            for k in range(3):
                a, b, c = corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]
                if found[c] < 0 <= min(found[a], found[b]) and (found[a], found[b]) in third:
                    found[c] = third[found[a], found[b]]
                    pending = True
    known = {tuple(sorted(t)) for t in triangles.tolist()}
    assert (found[used] >= 0).all() and len(set(found[used])) == len(used)
    assert all(tuple(sorted(found[t])) in known for t in skin)
    print(f"all {len(skin)} triangles of the head skin are in the body")
    return found, shift


def distances(points, triangles, start):
    """Shortest way along the edges from any of the first vertices."""
    around = defaultdict(set)
    for a, b, c in triangles.tolist():
        around[a] |= {b, c}
        around[b] |= {a, c}
        around[c] |= {a, b}
    result = np.full(len(points), np.inf)
    result[start] = 0
    queue = [(0.0, int(v)) for v in start]
    while queue:
        far, v = heapq.heappop(queue)
        if far > result[v]:
            continue
        for other in around[v]:
            way = far + float(np.linalg.norm(points[v] - points[other]))
            if way < result[other]:
                result[other] = way
                heapq.heappush(queue, (way, other))
    return result


def main(path):
    assert hashlib.sha256(path.read_bytes()).hexdigest() == SHA256, "not the expected GNM Body v4.0"
    model = np.load(path, allow_pickle=False)
    body = model["template_vertex_positions"].astype(float)
    triangles = model["triangles"]
    groups = {name: model["vertex_groups"][k] > 0.5 for k, name in enumerate(model["vertex_group_names"])}
    joints = {str(name): k for k, name in enumerate(model["joint_names"])}

    head, skin = read_head()
    found, shift = match(head, skin, body, triangles, np.where(groups["head"] & groups["skin"])[0])

    # Eyes, teeth and tongue stay as they are.
    covered = found >= 0
    target = np.where(covered[:, None], body[found] - shift, head)
    ours = np.full(len(body), -1)
    ours[found[covered]] = np.where(covered)[0]
    rest = np.where(~groups["head"])[0]
    ours[rest] = len(head) + np.arange(len(rest))

    in_head = groups["head"][triangles].sum(1)
    seam = np.unique(triangles[(in_head > 0) & (in_head < 3)])
    seam = seam[groups["head"][seam]]
    away = distances(body, triangles[(groups["head"] & groups["skin"])[triangles].all(1)], seam)
    share = np.ones(len(head))
    t = np.clip(away[found[covered]] / TRANSITION, 0, 1)
    share[covered] = t * t * (3 - 2 * t)
    share = np.round(share * 255).astype("u1")
    print(f"seam of {len(seam)} vertices; {((share > 0) & (share < 255)).sum()} in the transition")

    # Where clothes begin and end.
    weights, points = model["skinning_weights"], model["template_joint_positions"].astype(float)
    along = np.full(len(body), -0.1)
    for side in ("left", "right"):
        shoulder, elbow = points[joints[f"{side}_arm"]], points[joints[f"{side}_elbow"]]
        chain = [k for name, k in joints.items() if name.startswith((f"{side}_arm", f"{side}_elbow", f"{side}_hand"))]
        axis = (elbow - shoulder) / np.linalg.norm(elbow - shoulder)
        moved = weights[chain].sum(0)
        along += moved * ((body - shoulder) @ axis + 0.1)
    places = np.stack([along, body[:, 1] - body[:, 1].min()], axis=1)
    head_places = np.where(covered[:, None], places[found], [-0.1, 2.0])

    joined = ours[triangles[in_head < 3]]
    assert joined.min() >= 0
    output = b"SFBODY01" + struct.pack("<III", len(head), len(rest), len(joined))
    output += target.astype("<f4").tobytes()
    output += share.tobytes() + bytes(-len(share) % 4)
    output += (body[rest] - shift).astype("<f4").tobytes()
    output += np.concatenate([head_places, places[rest]]).astype("<f4").tobytes()
    output += joined.astype("<u4").tobytes()
    file = DATA / "body-core/data/body.bin"
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_bytes(output)
    print(f"{len(rest)} vertices and {len(joined)} triangles, {len(output) / 1e6:.1f} MB")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
