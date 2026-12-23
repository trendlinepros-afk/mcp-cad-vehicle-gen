"""A 3.5 t class mini excavator, designed part by part (acceptance machine 1)."""
import sys
sys.path.insert(0, sys.argv[1])
from common import *

OUT = sys.argv[2]
M = [
    mat("Paint", [0.95, 0.68, 0.05], roughness=0.35),
    mat("FrameDark", [0.08, 0.08, 0.09], roughness=0.55, wear=0.6),
    mat("Steel", [0.45, 0.45, 0.47], finish="bare_steel", metallic=0.9, roughness=0.4),
    mat("Track", [0.12, 0.12, 0.12], finish="bare_steel", metallic=0.7, roughness=0.6, wear=0.9),
    mat("Chrome", [0.92, 0.92, 0.92], finish="chrome", metallic=1.0, roughness=0.08),
    mat("Glass", [0.2, 0.25, 0.27], finish="glass", opacity=0.3, roughness=0.05),
    mat("Seat", [0.1, 0.1, 0.1], finish="fabric", roughness=0.9),
    mat("Plastic", [0.15, 0.15, 0.16], finish="plastic", roughness=0.7),
    mat("Lens", [0.95, 0.95, 0.9], finish="glass", opacity=0.6, roughness=0.05),
    mat("BucketSteel", [0.1, 0.1, 0.1], roughness=0.6, wear=0.95),
]
P = []

# ---- Undercarriage (the main body) ------------------------------------------
YT = 0.7          # track centre line
R_S, R_I = 0.2, 0.18
XS, XI = -0.85, 0.85
ZS, ZI = 0.26, 0.24
u = [
    rbox([1.0, 1.0, 0.25], [0, 0, 0.325], 0.04),
    rbox([0.84, 0.84, 0.07], [0, 0, 0.485], 0.02, material="Steel"),   # swing bearing ring (round enough under the deck)
]
for s in (1, -1):
    y = s * YT
    u += [
        rbox([0.7, 0.2, 0.16], [0, s * 0.55, 0.3], 0.03),               # leg into the frame
        rbox([1.2, 0.2, 0.17], [0, y, 0.275], 0.03),                     # track frame z .19 .. .36
        cyl(0.12, 0.098, [XS, s * 0.609, ZS], axis="y", fillet=0.01),    # final drive
        rbox([0.3, 0.075, 0.12], [-0.72, s * 0.6025, 0.26], 0.015),      # its bracket
        cyl(0.08, 0.098, [XI, s * 0.609, ZI], axis="y", fillet=0.01),    # idler axle boss
        rbox([0.3, 0.075, 0.1], [0.72, s * 0.6025, 0.24], 0.015),        # idler yoke
    ]
P.append(part("undercarriage", u, [0, 0, 0], "FrameDark"))

def disc(r, inner):
    # inner: which side of the wheel faces the machine (+1: +y side, -1: -y side)
    a, b = (-0.04, 0.03) if inner < 0 else (-0.03, 0.04)
    return [[0, a], [r - 0.01, a], [r, a + 0.01], [r, b - 0.01], [r - 0.01, b], [0, b]]

for s, side in ((1, "l"), (-1, "r")):
    inner = -s  # the machine is toward -y for the left track
    P.append(part(f"sprocket_{side}", [lathe(disc(R_S, inner), [0, 0, 0], material="Steel")], [XS, s * YT, ZS], "Steel",
                  parent="undercarriage", spins={"track": f"track_{side}", "radius": R_S}))
    P.append(part(f"idler_{side}", [lathe(disc(R_I, inner), [0, 0, 0], material="Steel")], [XI, s * YT, ZI], "Steel",
                  parent="undercarriage", spins={"track": f"track_{side}", "radius": R_I}))
    for k, x in enumerate((-0.35, 0.0, 0.35)):
        P.append(part(f"roller_{side}{k}", [lathe([[0, -0.12], [0.045, -0.12], [0.052, -0.11], [0.052, 0.11], [0.045, 0.12], [0, 0.12]], [0, 0, 0])],
                      [x, s * YT, 0.138], "Steel", parent="undercarriage", spins={"track": f"track_{side}", "radius": 0.052}))
    P.append(part(f"carrier_{side}", [lathe([[0, -0.1], [0.04, -0.1], [0.04, 0.1], [0, 0.1]], [0, 0, 0])],
                  [0.0, s * YT, 0.374], "Steel", parent="undercarriage", spins={"track": f"track_{side}", "radius": 0.04}))

# ---- Blade on two arms --------------------------------------------------------
BP = [0.5, 0, 0.33]   # blade pivot (in the carbody's front)
blade = [
    plate([[0.72, -0.3], [0.69, -0.15], [0.7, 0.0], [0.745, 0.06]], 0.025, 1.7, [0, 0, 0], material="Paint"),
    rbox([0.04, 1.7, 0.035], [0.735, 0, -0.29], 0.008, material="BucketSteel"),     # cutting edge
    rbox([0.15, 0.6, 0.1], [0.625, 0, -0.05], 0.015),                                  # cross member to the blade
]
for s in (1, -1):
    blade.append(prof([[-0.05, -0.05], [0.3, -0.12], [0.70, -0.2], [0.705, 0.03], [0.3, 0.04], [-0.04, 0.06]], 0.06, [0, s * 0.3, 0], edge=0.01, smooth=False))
blade_details = [
    detail("bolts", [0.755, 0, -0.29], [0, 90, 0], {"bolt": "Steel"}, size=0.012, washer=False, count=9, spacing=0.19, along="y"),
    detail("pin", [0, 0, 0], materials={"pin": "Steel"}, diameter=0.06, span=0.73),
]
P.append(part("blade", blade, BP, "Paint", parent="undercarriage",
              hinge={"axis": [0, 1, 0], "min_deg": -12, "max_deg": 18, "default_deg": 0}, details=blade_details))

# ---- Upper: deck, counterweight, hood, cab, boom bracket ----------------------
up = [
    rbox([1.45, 1.56, 0.12], [-0.1, 0, 0.06], 0.03),                                   # deck
    rbox([0.35, 1.5, 0.55], [-0.82, 0, 0.3], 0.08, bulge=0.02, material="FrameDark"),  # counterweight
    rbox([0.45, 1.5, 0.5], [-0.42, 0, 0.37], 0.06, crown=0.012),                       # engine hood
]
# Cab on the left: x -0.2 .. 0.6, y -0.05 .. 0.75, z 0.12 .. 1.955.
X0, X1, Y0, Y1 = -0.2, 0.6, -0.05, 0.75
for x in (X0 + 0.025, X1 - 0.025):
    for y in (Y0 + 0.025, Y1 - 0.025):
        up.append(rbox([0.05, 0.05, 1.765], [x, y, 1.0025], 0.012, material="FrameDark"))
up += [
    rbox([0.86, 0.86, 0.07], [0.2, 0.35, 1.92], 0.03, crown=0.02, material="Paint"),     # roof
    rbox([0.74, 0.74, 0.04], [0.2, 0.35, 0.14], 0.01, material="Plastic"),                # floor
    rbox([0.006, 0.71, 1.6], [X1 - 0.025, 0.35, 1.04], 0.002, material="Glass"),        # windscreen
    rbox([0.71, 0.006, 1.6], [0.2, Y1 - 0.025, 1.04], 0.002, material="Glass"),         # door glass
    rbox([0.71, 0.006, 1.6], [0.2, Y0 + 0.025, 1.04], 0.002, material="Glass"),         # right glass
    rbox([0.006, 0.71, 1.0], [X0 + 0.025, 0.35, 1.3], 0.002, material="Glass"),         # rear glass
    rbox([0.1, 0.1, 0.6], [0.45, 0.09, 0.46], 0.02, material="Plastic"),             # dash column (display)
]
FLOOR = 0.16
JOY_Y = (0.68, 0.025)
for y in JOY_Y:
    up.append(rbox([0.3, 0.07, 0.36], [0.15, y, FLOOR + 0.18], 0.02, material="Plastic"))   # joystick consoles
ud = [
    # Cab interior.
    detail("seat", [0.11, 0.35, FLOOR], materials={"cushion": "Seat", "frame": "FrameDark"}, width=0.44),
    *[detail("joystick", [0.2, y, FLOOR + 0.36], materials={"body": "Plastic", "boot": "Seat", "grip": "Plastic", "button": "Steel"}) for y in JOY_Y],
    *[detail("pedal", [0.38, y, FLOOR], materials={"metal": "FrameDark", "rubber": "Seat"}, width=0.09) for y in (0.27, 0.43)],
    detail("display", [0.45, 0.09, FLOOR + 0.6], [0, 0, 20], {"body": "Plastic", "screen": "Glass"}, size=[0.16, 0.11], post=0.1),
    # Roof: work light at the front, beacon in the middle.
    detail("work_light", [0.5, 0.35, 1.964], materials={"body": "FrameDark", "bracket": "FrameDark", "lens": "Lens"}),
    detail("beacon", [0.1, 0.35, 1.973], materials={"base": "FrameDark", "dome": "Lens"}),
    # Grab rails on the door posts, mirror on the front one.
    *[detail("grab_rail", [x, Y1, 0.5], [-90, 0, 0], {"rail": "FrameDark", "foot": "FrameDark"}, points=[[0, 0, 0], [0, -0.6, 0]])
      for x in (X0 + 0.025, X1 - 0.025)],
    detail("mirror", [X1 - 0.025, Y1, 1.2], materials={"arm": "FrameDark", "housing": "FrameDark", "glass": "Chrome"}),
    # Hood: exhaust, filler cap, louvres on the right side; counterweight bolts.
    detail("exhaust", [-0.45, -0.3, 0.629], materials={"pipe": "Steel", "bracket": "FrameDark", "cap": "Steel"}, diameter=0.07, height=0.4),
    detail("filler_cap", [-0.33, -0.55, 0.624], materials={"neck": "Paint", "cap": "FrameDark"}),
    detail("louvres", [-0.42, -0.75, 0.38], [90, 0, 0], {"frame": "FrameDark", "slats": "FrameDark"}, size=[0.3, 0.25]),
    detail("bolts", [-0.82, 0, 0.575], materials={"bolt": "Steel", "washer": "Steel"}, size=0.024, count=4, spacing=0.35, along="y"),
    # Boom foot pin through the bracket's lugs.
    detail("pin", [0.75, -0.35, 0.35], materials={"pin": "Steel", "boss": "FrameDark"}, diameter=0.06, span=0.35),
]
# Boom bracket: base and two lugs, the boom foot between them.
up.append(rbox([0.45, 0.32, 0.1], [0.775, -0.35, 0.15], 0.02, material="FrameDark"))
for s in (1, -1):
    up.append(prof([[0.58, 0.15], [0.86, 0.15], [0.86, 0.42], [0.7, 0.48], [0.58, 0.35]], 0.04, [0, -0.35 + s * 0.12, 0], material="FrameDark", edge=0.008))
P.append(part("upper", up, [0, 0, 0.52], "Paint", parent="undercarriage",
              hinge={"axis": [0, 0, 1], "min_deg": -180, "max_deg": 180, "default_deg": 0},
              contacts=[{"with": "undercarriage", "kind": "pin", "point": [0, 0, 0], "radius": 0.5}], details=ud))

# ---- Boom ---------------------------------------------------------------------
boom_outline = [[-0.12, 0.05], [0.5, 0.55], [1.1, 0.98], [1.5, 1.0], [2.0, 0.85], [2.35, 0.68], [2.35, 0.52],
                [2.0, 0.6], [1.5, 0.78], [1.1, 0.74], [0.55, 0.3], [0.0, -0.12], [-0.12, -0.05]]
boom = [prof(boom_outline, 0.16, [0, 0, 0], edge=0.015)]
for s in (1, -1):   # lugs for the stick cylinder's base
    boom.append(prof([[0.85, 0.75], [1.15, 0.85], [1.12, 1.38], [0.94, 1.38]], 0.018, [0, s * 0.068, 0], edge=0.005))
for s in (1, -1):   # lugs under the belly for the boom cylinder's rod
    boom.append(prof([[0.85, 0.6], [1.15, 0.78], [1.1, 0.45], [0.95, 0.42]], 0.03, [0, s * 0.05, 0], edge=0.006))
def catmull(pts, segs, spacing=0.01):
    """The boom's outline as the builder smooths it (closed centripetal Catmull-Rom)."""
    n, out = len(pts), []
    for s in segs:
        p0, p1, p2, p3 = (pts[(s + k) % n] for k in (-1, 0, 1, 2))
        knot = lambda a, b: max(math.dist(a, b), 1e-5) ** 0.5
        t1 = knot(p0, p1); t2 = t1 + knot(p1, p2); t3 = t2 + knot(p2, p3)
        steps = max(1, min(48, math.ceil(math.dist(p1, p2) / spacing)))
        for k in range(steps):
            t = t1 + (t2 - t1) * k / steps
            L = lambda a, b, ta, tb: [a[i] * (tb - t) / (tb - ta) + b[i] * (t - ta) / (tb - ta) for i in (0, 1)]
            a1, a2, a3 = L(p0, p1, 0, t1), L(p1, p2, t1, t2), L(p2, p3, t2, t3)
            b1, b2 = L(a1, a2, 0, t2), L(a2, a3, t1, t3)
            out.append(L(b1, b2, t1, t2))
    return out

TOP = catmull(boom_outline, range(4))   # the top edge, rear to front
def on_top(x, h):
    """Point h above the boom's top at x, and the top's slope angle there (deg)."""
    i = min(range(len(TOP) - 1), key=lambda k: abs(TOP[k][0] - x))
    (x0, z0), (x1, z1) = TOP[i], TOP[i + 1]
    t = (x1 - x0, z1 - z0); l = math.hypot(*t); t = (t[0] / l, t[1] / l)
    zc = z0 + (z1 - z0) * (x - x0) / (x1 - x0)
    return [x - t[1] * h, zc + t[0] * h], math.degrees(math.atan2(t[1], t[0])), t

HOSE_H = 0.03
boom_details = []
XA, XB = 0.36, 1.22
for xb in (XA, XB):   # bulkhead blocks the hoses plug into, the hoses leave along the top
    c, ang, _ = on_top(xb, 0.015)
    boom.append(rbox([0.08, 0.12, 0.07], [c[0], 0, c[1]], 0.01, material="FrameDark", rot=[0, -ang, 0]))
for y in (-0.032, 0.032):
    pts = []
    for x in [XA + 0.04, 0.55, 0.75, 0.95, 1.08, XB - 0.04]:
        p, _, _ = on_top(x, HOSE_H)
        pts.append([round(p[0], 4), y, round(p[1], 4)])
    boom_details.append(detail("hose", materials={"hose": "Track", "metal": "Steel"}, points=pts, diameter=0.025, sag=0.0, clamps=2))
P.append(part("boom", boom, [0.75, -0.35, 0.35], "Paint", parent="upper",
              hinge={"axis": [0, 1, 0], "min_deg": -55, "max_deg": 25, "default_deg": 0}, details=boom_details))

# ---- Stick: a body with cheek plates either side of the boom's tip ------------
stick = [prof([[-0.1, -0.1], [0.1, -0.12], [0.14, -0.5], [0.33, -1.22], [0.3, -1.36], [0.17, -1.37], [-0.04, -0.6], [-0.12, -0.2]], 0.14, [0, 0, 0], edge=0.012)]
for s in (1, -1):
    stick.append(prof([[-0.36, 0.45], [-0.05, 0.14], [0.1, 0.0], [0.05, -0.25], [-0.1, -0.2], [-0.2, 0.05], [-0.4, 0.36]], 0.03, [0, s * 0.095, 0], edge=0.006))
    stick.append(prof([[0.08, -0.18], [0.36, -0.24], [0.36, -0.4], [0.1, -0.47]], 0.025, [0, s * 0.06, 0], edge=0.005))   # bucket cylinder lugs
P.append(part("stick", stick, [2.25, 0, 0.6], "Paint", parent="boom",
              hinge={"axis": [0, 1, 0], "min_deg": -30, "max_deg": 60, "default_deg": 0},
              details=[detail("pin", materials={"pin": "Steel"}, diameter=0.05, span=0.28)]))   # stick pin through the boom's tip

# ---- Bucket (curved wrapper between side plates; ears straddle the stick) ----
S = 0.55
A = (-0.22, 1.2)
def b(p):
    return [round(p[0] * S - A[0] * S, 4), round(p[1] * S - A[1] * S, 4)]
wrap = [b(p) for p in [(0.0, 0.95), (-0.34, 0.95), (-0.56, 0.82), (-0.66, 0.55), (-0.6, 0.22), (-0.42, 0.0), (-0.12, -0.08), (0.55, -0.08)]]
def offset(pts, d):
    out = []
    for i, p in enumerate(pts):
        a = pts[max(i - 1, 0)]; c = pts[min(i + 1, len(pts) - 1)]
        dx, dz = c[0] - a[0], c[1] - a[1]; l = math.hypot(dx, dz)
        out.append([p[0] - dz / l * d, p[1] + dx / l * d])
    return out
outer = offset(wrap, 0.012)
side = [outer[0], outer[0]] + outer[1:-1] + [b((0.6, -0.1)), b((0.6, -0.1)), b((0.33, 0.36)), b((0.12, 0.75)), b((0.0, 0.97)), b((0.0, 0.97))]
W = 0.5
bucket = [plate(wrap, 0.012, W + 0.002, [0, 0, 0], material="BucketSteel")]
for s in (1, -1):
    bucket.append(prof(side, 0.014, [0, s * (W / 2 + 0.007), 0], material="BucketSteel", edge=0.003))
    ear = [[-0.07, -0.13], [-0.07, -0.13], [-0.075, 0.03], [-0.03, 0.065], [0.05, 0.07], [0.16, 0.1], [0.24, 0.09], [0.265, 0.03], [0.22, -0.03], [0.13, -0.13], [0.13, -0.13]]
    bucket.append(prof(ear, 0.03, [0, s * 0.09, 0], material="BucketSteel", edge=0.005,
                       holes=[circle([0, 0], 0.023), circle([0.2, 0.05], 0.022)]))
for k in range(4):
    y = -0.19 + k * 0.127
    tooth = [b(p) for p in [(0.45, -0.105), (0.45, -0.105), (0.66, -0.115), (0.84, -0.092), (0.86, -0.08), (0.66, -0.04), (0.45, -0.03), (0.45, -0.03)]]
    bucket.append(prof(tooth, 0.05, [0, y, 0], material="Steel", edge=0.004))
B_LINK = [0.2, 0.05]
P.append(part("bucket", bucket, [0.25, 0, -1.3], "BucketSteel", parent="stick",
              hinge={"axis": [0, 1, 0], "min_deg": -70, "max_deg": 90, "default_deg": 0},
              details=[detail("pin", materials={"pin": "Steel"}, diameter=0.044, span=0.263)]))   # bucket pin through the stick

# ---- Cylinders ---------------------------------------------------------------------
CYL = [
    {"name": "boom_cyl", "from": "upper", "from_point": [0.97, -0.35, 0.21], "to": "boom", "to_point": [1.02, 0, 0.5],
     "radius": 0.05, "bore": 0.08, "rod": 0.045, "lever": "boom"},
    {"name": "stick_cyl", "from": "boom", "from_point": [1.02, 0, 1.3], "to": "stick", "to_point": [-0.32, 0, 0.38],
     "radius": 0.045, "bore": 0.07, "rod": 0.04, "lever": "stick"},
    {"name": "bucket_cyl", "from": "stick", "from_point": [0.3, 0, -0.32], "to": "bucket", "to_point": [B_LINK[0], 0, B_LINK[1]],
     "radius": 0.035, "bore": 0.065, "rod": 0.035, "lever": "bucket"},
    {"name": "blade_cyl", "from": "undercarriage", "from_point": [0.52, 0, 0.40], "to": "blade", "to_point": [0.55, 0, -0.03],
     "radius": 0.04, "bore": 0.08, "rod": 0.045, "lever": "blade"},
]
for c in CYL:
    c.update({"barrel_material": "Paint", "rod_material": "Chrome", "fitting_material": "Steel"})

TRACKS = [{"name": f"track_{side}", "parent": "undercarriage", "rear": [XS, ZS], "front": [XI, ZI], "rear_radius": R_S,
           "front_radius": R_I, "y": s * YT, "shoe_width": 0.3, "shoe_pitch": 0.1, "material": "Track"} for s, side in ((1, "l"), (-1, "r"))]

save(OUT + "/mini_ex_machine.json", {"materials": M, "parts": P, "tracks": TRACKS, "cylinders": CYL, "condition": 0.2})
save(OUT + "/mini_ex_game.json", {
    "id": "mini_excavator_35", "name": "3.5 t Mini Excavator", "kind": "tracked", "controls": "excavator", "shelf": "excavator",
    "price": 52000, "fuel_tank_l": 45,
    "bodies": {"Chassis": {"mass_kg": 1300, "parts": ["undercarriage"]}, "Upper": {"mass_kg": 1500}, "Boom": {"mass_kg": 190},
               "Stick": {"mass_kg": 95}, "Bucket": {"mass_kg": 85}, "Blade": {"mass_kg": 160}},
    "com": [-0.15, 0.0, 0.62],
    "machine": {"engine": {"power": 18000.0, "governed_rpm": 2400.0, "idle_rpm": 1100.0, "travel_kmh": [2.6, 4.6],
                           "tractive_kn": 30.0, "travel_kw": 14.0}},
    "motors": {"Upper": {"lever": "swing", "deg_per_s": 54, "torque_nm": 6000, "flow_m3s": 0.0005}},
    "cylinders": {c["name"]: {"bore": c["bore"], "rod": c["rod"], "lever": c["lever"]} for c in CYL},
    "system_pressure": 24500000, "pump_flow": 0.0015,
    "seat": {"point": [0.12, 0.35, 1.12], "camera": [0.17, 0.35, 1.8], "exit": [0.1, 1.3, 0.0], "body": "Upper"},
    "lamps": [{"point": [0.55, 0.35, 2.58], "aim": [1, 0, -0.25], "kind": "work", "body": "Upper", "name": "Work"}],
    "sheet": {"levers": {"blade": {"label": "Dozer blade"}}},
    "estimated": ["bodies", "com", "machine.engine", "motors.Upper", "cylinders", "pump_flow"],
})
print("ok")
