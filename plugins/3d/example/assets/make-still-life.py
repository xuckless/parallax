#!/usr/bin/env python3
"""Writes still-life.glb, the model of parallax-3d's example (docs/plugin-3d.md): a table top with a turned vase, a
torus, a stack of boxes, a faceted stone, a pane of glass and a fence with holes. Between them they have what the plugin
reads: a tree of nodes, one of them mirrored, textures (repeated, and with a cut-out alpha), a blended and a double-sided
material, a mesh without normals, 16-bit and 32-bit indices, a triangle strip and a camera.
Usage: python3 make-still-life.py   (no dependencies)"""
import json
import math
import struct
import zlib
from pathlib import Path

blob = bytearray()
views, accessors, meshes, nodes, materials, images, textures = [], [], [], [], [], [], []


def view(data):
    while len(blob) % 4:
        blob.append(0)
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
    blob.extend(data)
    return len(views) - 1


def accessor(rows, kind):
    size = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[kind]
    if kind == "SCALAR":
        code, component = ("H", 5123) if max(rows) < 65536 and len(rows) % 2 == 0 else ("I", 5125)
        data = struct.pack(f"<{len(rows)}{code}", *rows)
        entry = {}
    else:
        component = 5126
        data = struct.pack(f"<{len(rows) * size}f", *(number for row in rows for number in row))
        entry = {"min": [min(axis) for axis in zip(*rows)], "max": [max(axis) for axis in zip(*rows)]}
        # Rounded to the file's 32-bit numbers, as the limits of what is in it.
        entry = {key: [struct.unpack("<f", struct.pack("<f", n))[0] for n in row] for key, row in entry.items()}
    accessors.append(
        {"bufferView": view(data), "componentType": component, "count": len(rows), "type": kind, **entry}
    )
    return len(accessors) - 1


def mesh(name, material, positions, indices=None, normals=None, uvs=None, mode=4):
    attributes = {"POSITION": accessor(positions, "VEC3")}
    if normals:
        attributes["NORMAL"] = accessor(normals, "VEC3")
    if uvs:
        attributes["TEXCOORD_0"] = accessor(uvs, "VEC2")
    primitive = {"attributes": attributes, "material": material, "mode": mode}
    if indices:
        primitive["indices"] = accessor(indices, "SCALAR")
    meshes.append({"name": name, "primitives": [primitive]})
    return len(meshes) - 1


def node(name, **parts):
    nodes.append({"name": name, **parts})
    return len(nodes) - 1


def png(side, pixel):
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(side)) for y in range(side))
    chunk = lambda tag, data: struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    header = struct.pack(">IIBBBBB", side, side, 8, 6, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")
    images.append({"bufferView": view(data), "mimeType": "image/png"})
    textures.append({"source": len(images) - 1, "sampler": 0})
    return len(textures) - 1


def material(name, color, texture=None, **more):
    base = {"baseColorFactor": color, "metallicFactor": 0}
    if texture is not None:
        base["baseColorTexture"] = {"index": texture}
    materials.append({"name": name, "pbrMetallicRoughness": base, **more})
    return len(materials) - 1


def box(width, height, depth):
    positions, normals, uvs, indices = [], [], [], []
    for axis in range(3):
        for sign in (1, -1):
            normal = [0, 0, 0]
            normal[axis] = sign
            u, v = (axis + 1) % 3, (axis + 2) % 3
            start = len(positions)
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                corner = [0, 0, 0]
                corner[axis], corner[u], corner[v] = sign, a * sign, b
                positions.append([c * s / 2 for c, s in zip(corner, (width, height, depth))])
                normals.append(normal)
                uvs.append([(a + 1) / 2 * (width, height, depth)[u], (b + 1) / 2 * (width, height, depth)[v]])
            indices += [start, start + 1, start + 2, start, start + 2, start + 3]
    return {"positions": positions, "normals": normals, "uvs": uvs, "indices": indices}


def turned(profile, around):
    """A profile of (radius, height) from the bottom up, turned about y."""
    positions, normals, indices = [], [], []
    for at, (radius, height) in enumerate(profile):
        before, after = profile[max(at - 1, 0)], profile[min(at + 1, len(profile) - 1)]
        out, up = after[1] - before[1], before[0] - after[0]
        length = math.hypot(out, up) or 1
        for step in range(around + 1):
            angle = step / around * math.tau
            c, s = math.cos(angle), math.sin(angle)
            positions.append([radius * c, height, -radius * s])
            normals.append([out / length * c, up / length, -out / length * s])
    ring = around + 1
    for row in range(len(profile) - 1):
        for step in range(around):
            a = row * ring + step
            indices += [a, a + 1, a + ring + 1, a, a + ring + 1, a + ring]
    return {"positions": positions, "normals": normals, "indices": indices}


def torus(big, small, around, about):
    ring = [
        (big + small * math.cos(step / about * math.tau), small * math.sin(step / about * math.tau))
        for step in range(about + 1)
    ]
    shape = turned(ring, around)
    for at in range(len(shape["normals"])):
        angle = at % (around + 1) / around * math.tau
        x, y, z = shape["positions"][at]
        shape["normals"][at] = [(x - big * math.cos(angle)) / small, y / small, (z + big * math.sin(angle)) / small]
    return shape


def stone():
    """An icosahedron with no normals: a reader makes it flat."""
    g = (1 + math.sqrt(5)) / 2
    positions = [[-1, g, 0], [1, g, 0], [-1, -g, 0], [1, -g, 0], [0, -1, g], [0, 1, g],
                 [0, -1, -g], [0, 1, -g], [g, 0, -1], [g, 0, 1], [-g, 0, -1], [-g, 0, 1]]
    faces = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2],
             [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5],
             [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]]
    return {"positions": positions, "indices": [corner for face in faces for corner in face]}


EYE = [2.9, 3.0, 5.6]


def looking(eye, target):
    """The rotation of a camera (it looks along -z) at eye that looks at target: yaw, then pitch."""
    x, y, z = (a - b for a, b in zip(eye, target))
    yaw, pitch = math.atan2(x, z), -math.atan2(y, math.hypot(x, z))
    sy, cy, sp, cp = math.sin(yaw / 2), math.cos(yaw / 2), math.sin(pitch / 2), math.cos(pitch / 2)
    return [cy * sp, sy * cp, -sy * sp, cy * cp]


check = png(64, lambda x, y: (222, 210, 190, 255) if (x // 32 + y // 32) % 2 else (150, 118, 88, 255))
holes = png(64, lambda x, y: (90, 130, 100, 255 if x % 32 < 8 or y % 32 < 8 else 0))
table = material("Table", [1, 1, 1, 1], check)
clay = material("Clay", [0.62, 0.17, 0.09, 1], doubleSided=True)
brass = material("Brass", [0.75, 0.48, 0.12, 1])
paint = [material(f"Paint {n + 1}", c) for n, c in enumerate(([0.05, 0.22, 0.6, 1], [0.8, 0.62, 0.1, 1], [0.7, 0.1, 0.12, 1]))]
rock = material("Rock", [0.25, 0.42, 0.36, 1])
glass = material("Glass", [0.35, 0.65, 0.85, 0.35], alphaMode="BLEND", doubleSided=True)
fence = material("Fence", [1, 1, 1, 1], holes, alphaMode="MASK", alphaCutoff=0.5, doubleSided=True)

top = box(6, 0.2, 6)
vase = turned(
    [(0.01, 0), (0.32, 0), (0.42, 0.12), (0.5, 0.4), (0.46, 0.75), (0.3, 1.05), (0.2, 1.25), (0.22, 1.4), (0.32, 1.5)], 48
)
pane = {
    "positions": [[-0.8, 0, 0], [0.8, 0, 0], [-0.8, 1.4, 0], [0.8, 1.4, 0]],
    "normals": [[0, 0, 1]] * 4,
    "mode": 5,
}
grid = {
    "positions": [[-0.9, 0, 0], [0.9, 0, 0], [0.9, 0.9, 0], [-0.9, 0.9, 0]],
    "normals": [[0, 0, 1]] * 4,
    "uvs": [[0, 2], [4, 2], [4, 0], [0, 0]],
    "indices": [0, 1, 2, 0, 2, 3],
}
cube = [mesh(f"Box {n + 1}", paint[n], **box(1, 1, 1)) for n in range(3)]

boxes = node(
    "Boxes",
    translation=[-1.5, 0, -0.9],
    children=[
        node("Blue box", mesh=cube[0], translation=[0, 0.45, 0], scale=[0.9, 0.9, 0.9]),
        node("Yellow box", mesh=cube[1], translation=[0.05, 1.2, 0], scale=[0.6, 0.6, 0.6], rotation=[0, 0.38268343, 0, 0.92387953]),
        # Mirrored: its triangles run the other way round.
        node("Red box", mesh=cube[2], translation=[0, 1.7, 0], scale=[-0.4, 0.4, 0.4]),
    ],
)
root = node(
    "Still life",
    children=[
        node("Table top", mesh=mesh("Table top", table, **top), translation=[0, -0.1, 0]),
        node("Vase", mesh=mesh("Vase", clay, **vase), translation=[0.2, 0, -0.5]),
        node("Ring", mesh=mesh("Ring", brass, **torus(0.42, 0.13, 64, 24)), translation=[-0.7, 0.13, 1.2]),
        boxes,
        node("Stone", mesh=mesh("Stone", rock, **stone()), translation=[1.7, 0.4, 0.2], scale=[0.27, 0.27, 0.27]),
        node("Glass", mesh=mesh("Glass", glass, **pane), translation=[0.9, 0, 1.1], rotation=[0, -0.17364818, 0, 0.98480775]),
        node("Fence", mesh=mesh("Fence", fence, **grid), translation=[0.6, 0, -2], rotation=[0, -0.08715574, 0, 0.9961947]),
        node("Camera", camera=0, translation=EYE, rotation=looking(EYE, [0, 0.55, 0])),
    ],
)
document = {
    "asset": {"version": "2.0", "generator": "plugins/3d/example/assets/make-still-life.py"},
    "scene": 0,
    "scenes": [{"nodes": [root]}],
    "nodes": nodes,
    "meshes": meshes,
    "materials": materials,
    "textures": textures,
    "images": images,
    "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}],
    "cameras": [{"type": "perspective", "perspective": {"yfov": 0.7, "znear": 0.1, "zfar": 100}}],
    "accessors": accessors,
    "bufferViews": views,
    "buffers": [{"byteLength": len(blob)}],
}
text = json.dumps(document, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
blob.extend(b"\0" * (-len(blob) % 4))
out = struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob))
out += struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob
Path(__file__).with_name("still-life.glb").write_bytes(out)
print(f"still-life.glb: {len(out)} bytes, {len(nodes)} nodes, {len(meshes)} meshes")
