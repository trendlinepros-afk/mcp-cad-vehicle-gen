import json, math

def mat(name, color, finish="paint", roughness=0.45, metallic=0.0, opacity=1.0, wear=0.3):
    return {"name": name, "color": color, "finish": finish, "roughness": roughness, "metallic": metallic, "opacity": opacity, "wear": wear}

def rbox(size, pos, r=0.02, material=None, crown=0.0, bulge=0.0, rot=None):
    s = {"shape": {"type": "rounded_box", "size": size, "radius": r, "crown": crown, "bulge": bulge}, "position": pos}
    if material: s["material"] = material
    if rot: s["rotation_deg"] = rot
    return s

def cyl(radius, length, pos, axis="z", material=None, fillet=0.0):
    s = {"shape": {"type": "cylinder", "radius": radius, "length": length, "axis": axis}, "position": pos, "fillet": fillet}
    if material: s["material"] = material
    return s

def lathe(profile, pos, axis="y", material=None):
    s = {"shape": {"type": "lathe", "profile": profile, "axis": axis}, "position": pos}
    if material: s["material"] = material
    return s

def prof(points, thickness, pos, axis="y", material=None, edge=0.01, holes=None, smooth=True):
    s = {"shape": {"type": "extrude", "points": points, "thickness": thickness, "axis": axis, "smooth": smooth, "edge_radius": edge, "holes": holes or []}, "position": pos}
    if material: s["material"] = material
    return s

def plate(path, thickness, width, pos, axis="y", material=None, edge=0.004):
    s = {"shape": {"type": "plate", "path": path, "thickness": thickness, "width": width, "axis": axis, "edge_radius": edge}, "position": pos}
    if material: s["material"] = material
    return s

def tube(a, b, r, material=None):
    s = {"shape": {"type": "tube", "from": a, "to": b, "radius": r}}
    if material: s["material"] = material
    return s

def sweep(path, r, material=None):
    s = {"shape": {"type": "sweep", "path": path, "radius": r}}
    if material: s["material"] = material
    return s

def circle(c, r, n=12):
    return [[c[0] + r * math.cos(2 * math.pi * k / n), c[1] + r * math.sin(2 * math.pi * k / n)] for k in range(n)]

def detail(kind, pos=(0, 0, 0), rot=(0, 0, 0), materials=None, **params):
    """A ready-made detail (bolts, hose, pin, seat...) for a part's "details"."""
    d = {"kind": kind, "position": [round(v, 4) for v in pos], "rotation_deg": list(rot)}
    d.update(params)
    if materials: d["materials"] = materials
    return d

def part(name, shapes, pos, material, parent=None, hinge=None, spins=None, contacts=None, details=None):
    p = {"name": name, "shapes": shapes, "position": pos, "material": material}
    if details: p["details"] = details
    if parent: p["parent"] = parent
    if hinge: p["hinge"] = hinge
    if spins: p["spins_with"] = spins
    if contacts: p["contacts"] = contacts
    return p

def save(path, obj):
    json.dump(obj, open(path, "w"), indent=1)
