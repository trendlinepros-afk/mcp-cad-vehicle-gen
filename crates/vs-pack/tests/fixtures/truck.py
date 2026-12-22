"""A single-axle dump truck, designed part by part (acceptance machine 2)."""
import sys
sys.path.insert(0, sys.argv[1])
from common import *

OUT = sys.argv[2]
M = [
    mat("Paint", [0.8, 0.12, 0.08], roughness=0.3),
    mat("BedPaint", [0.25, 0.25, 0.27], roughness=0.5, wear=0.9),
    mat("FrameDark", [0.06, 0.06, 0.07], roughness=0.55, wear=0.6),
    mat("Steel", [0.5, 0.5, 0.52], finish="bare_steel", metallic=0.9, roughness=0.35),
    mat("Chrome", [0.92, 0.92, 0.92], finish="chrome", metallic=1.0, roughness=0.08),
    mat("TyreRubber", [0.05, 0.05, 0.05], finish="rubber", roughness=0.9),
    mat("Glass", [0.2, 0.25, 0.27], finish="glass", opacity=0.3, roughness=0.05),
    mat("MirrorGlass", [0.7, 0.75, 0.78], finish="glass", opacity=0.9, roughness=0.02),
    mat("Lens", [0.95, 0.95, 0.9], finish="glass", opacity=0.6, roughness=0.05),
    mat("TailLens", [0.8, 0.05, 0.05], finish="glass", opacity=0.6, roughness=0.05),
    mat("Seat", [0.12, 0.12, 0.12], finish="fabric", roughness=0.9),
]
P = []
R, TW = 0.5, 0.3          # wheel radius, tyre width
XF, XR = 2.2, -1.8        # axles
YW = 0.98                 # wheel centre, sideways

# ---- Frame (the main body): rails, cross members, axles, springs ---------------
f = []
for s in (1, -1):
    f.append(rbox([5.58, 0.1, 0.2], [-0.09, s * 0.45, 0.85], 0.015, material="FrameDark"))            # rails x -2.88 .. 2.7
    f.append(rbox([0.1, 0.13, 0.14], [-2.84, s * 0.45, 0.87], 0.015, material="Steel"))                # bed hinge brackets
for x in (2.55, 1.0, -2.7):
    f.append(rbox([0.12, 0.8, 0.16], [x, 0, 0.85], 0.015, material="FrameDark"))                      # cross members
for s in (1, -1):
    f.append(rbox([0.16, 0.03, 0.46], [-1.2, s * 0.105, 0.55], 0.008, material="FrameDark"))       # hoist hanger plates either side of the barrel
f.append(rbox([0.12, 0.8, 0.16], [-1.2, 0, 0.85], 0.015, material="FrameDark"))                     # its cross member
for x in (XF, XR):
    f.append(rbox([0.16, 2.0, 0.12], [x, 0, R], 0.02, material="FrameDark"))                          # axle beam
    for s in (1, -1):
        f.append(rbox([1.0, 0.09, 0.19], [x, s * 0.45, 0.655], 0.02, material="Steel"))                # leaf spring .56 .. .75
f.append(rbox([0.18, 2.3, 0.3], [2.79, 0, 0.65], 0.03, material="Paint"))                             # bumper on the rail ends
f.append(lathe([[0, -0.4], [0.24, -0.4], [0.26, -0.38], [0.26, 0.38], [0.24, 0.4], [0, 0.4]], [0.4, 0.68, 0.55], axis="x", material="Steel"))  # fuel tank
f.append(rbox([0.2, 0.12, 0.08], [0.4, 0.56, 0.75], 0.01, material="FrameDark"))                      # tank strap bracket
P.append(part("frame", f, [0, 0, 0], "FrameDark"))

def wheel(name, x, s):
    # Tyre with bulging sidewalls, a rim and a hub with its nuts, facing out on its side.
    o = 1 if s > 0 else -1
    tyre = lathe([[0.33, -0.15], [0.42, -0.155], [0.49, -0.13], [0.5, -0.08], [0.5, 0.08], [0.49, 0.13], [0.42, 0.155], [0.33, 0.15]], [0, 0, 0], material="TyreRubber")
    rim = lathe([[0, -0.1 * o], [0.33, -0.1 * o], [0.33, 0.12 * o], [0.2, 0.12 * o], [0.12, 0.08 * o], [0, 0.08 * o]] if o > 0 else
                [[0, 0.08 * o], [0.12, 0.08 * o], [0.2, 0.12 * o], [0.33, 0.12 * o], [0.33, -0.1 * o], [0, -0.1 * o]], [0, 0, 0], material="Steel")
    hub = cyl(0.09, 0.06, [0, o * 0.13, 0], axis="y", material="Chrome", fillet=0.01)
    return part(name, [tyre, rim, hub], [x, s * YW, R], "TyreRubber", parent="frame")

for x, a in ((XF, "f"), (XR, "r")):
    for s, side in ((1, "l"), (-1, "r")):
        P.append(wheel(f"wheel_{a}{side}", x, s))

# ---- Cab, hood, fenders -------------------------------------------------------------
cab = [
    rbox([1.3, 2.0, 1.5], [1.3, 0, 1.75], 0.12, crown=0.04, material="Paint"),                     # cab shell x .65 .. 1.95, z 1.0 .. 2.5
    rbox([0.004, 1.7, 0.75], [1.952, 0, 2.05], 0.003, material="Glass"),                           # windscreen
    rbox([0.75, 0.004, 0.6], [1.45, 1.002, 2.05], 0.003, material="Glass"),                       # door windows
    rbox([0.75, 0.004, 0.6], [1.45, -1.002, 2.05], 0.003, material="Glass"),
    rbox([0.004, 1.2, 0.45], [0.648, 0, 2.1], 0.003, material="Glass"),                            # rear window
    rbox([0.02, 0.02, 1.2], [1.1, 1.004, 1.6], 0.006, material="FrameDark"),                      # door gap lines
    rbox([0.02, 0.02, 1.2], [1.1, -1.004, 1.6], 0.006, material="FrameDark"),
]
for s in (1, -1):
    # Mirror: arm out of the door pillar, housing, glass facing back.
    cab.append(tube([1.75, s * 0.95, 2.0], [2.05, s * 1.25, 2.0], 0.015, material="FrameDark"))
    cab.append(rbox([0.08, 0.2, 0.32], [2.05, s * 1.3, 1.95], 0.02, material="FrameDark"))
    cab.append(rbox([0.004, 0.17, 0.28], [2.008, s * 1.3, 1.95], 0.002, material="MirrorGlass"))
    # Grab handle on standoffs by the door.
    cab.append(sweep([[0.9, s * 0.98, 1.3], [0.9, s * 1.06, 1.33], [0.9, s * 1.06, 1.87], [0.9, s * 0.98, 1.9]], 0.014, material="Chrome"))
    # Step on a bracket from the rail.
    cab.append(rbox([0.35, 0.22, 0.03], [1.3, s * 1.0, 0.55], 0.008, material="Steel"))
    cab.append(rbox([0.06, 0.56, 0.06], [1.3, s * 0.72, 0.58], 0.008, material="FrameDark"))
    cab.append(rbox([0.06, 0.06, 0.22], [1.3, s * 0.47, 0.65], 0.008, material="FrameDark"))
cab.append(rbox([0.5, 1.9, 0.1], [1.3, 0, 1.0], 0.02, material="FrameDark"))                    # cab mounts on the rails
cab.append(rbox([0.45, 0.5, 0.12], [1.35, 0.45, 1.45], 0.04, crown=0.02, material="Seat"))
cab.append(rbox([0.1, 0.5, 0.6], [1.1, 0.45, 1.8], 0.04, material="Seat"))
# Open exhaust stack at the cab's back corner, with a visible bore, on brackets.
cab.append(lathe([[0.05, 0.0], [0.06, 0.0], [0.06, 1.25], [0.05, 1.25], [0.05, 1.0]], [0.78, -1.1, 1.4], axis="z", material="Chrome"))
cab.append(rbox([0.06, 0.2, 0.08], [0.78, -1.0, 2.2], 0.01, material="FrameDark"))
cab.append(rbox([0.06, 0.2, 0.08], [0.78, -1.0, 1.6], 0.01, material="FrameDark"))
P.append(part("cab", cab, [0, 0, 0], "Paint", parent="frame"))

hood = [
    rbox([0.3, 0.92, 0.14], [2.5, 0, 1.0], 0.02, material="FrameDark"),                              # radiator support on the rails
    rbox([0.91, 1.5, 0.65], [2.44, 0, 1.375], 0.12, crown=0.05, bulge=0.02, material="Paint"),      # hood x 1.985 .. 2.895, z 1.05 .. 1.7
    rbox([0.03, 1.1, 0.5], [2.9, 0, 1.38], 0.02, material="FrameDark"),                            # grille
]
for k in range(5):
    hood.append(rbox([0.02, 1.0, 0.025], [2.918, 0, 1.18 + k * 0.09], 0.006, material="Chrome"))    # grille bars
for s in (1, -1):
    hood.append(plate([[XF - 0.55, 0.55], [XF - 0.36, 0.9], [XF, 1.1], [XF + 0.36, 0.9], [XF + 0.55, 0.55]], 0.02, 0.4, [0, s * YW, 0], material="Paint"))
    hood.append(rbox([0.2, 0.34, 0.06], [XF - 0.36, s * 0.65, 0.91], 0.01, material="FrameDark"))  # fender brackets to the rail
    hood.append(rbox([0.2, 0.34, 0.06], [XF + 0.36, s * 0.65, 0.91], 0.01, material="FrameDark"))
    hood.append(rbox([0.04, 0.22, 0.12], [2.89, s * 0.6, 1.2], 0.02, material="Lens"))              # head lamp, set into the hood's face
P.append(part("hood", hood, [0, 0, 0], "Paint", parent="frame"))

# ---- Bed: tips about pins at the frame's tail -----------------------------------------
PIV = [-2.85, 0, 0.95]
BL, BW, BH = 3.25, 2.3, 0.8      # inside length, width, side height
x0 = 0.0                           # tail end of the floor, in the bed's frame (the pivot)
bed = [
    rbox([BL, BW, 0.06], [x0 + BL / 2, 0, 0.09], 0.01, material="BedPaint"),                       # floor z .06 .. .12
    rbox([0.08, BW, BH], [x0 + BL + 0.04, 0, 0.06 + BH / 2], 0.015, material="BedPaint"),          # front wall
    rbox([0.2, BW, 0.05], [x0 + BL + 0.12, 0, 0.06 + BH - 0.025], 0.015, material="BedPaint"),      # cab shield
]
for s in (1, -1):
    bed.append(rbox([BL, 0.05, BH], [x0 + BL / 2, s * (BW / 2 - 0.025), 0.06 + BH / 2], 0.012, material="BedPaint"))   # sides
    bed.append(rbox([BL + 0.1, 0.12, 0.06], [x0 + BL / 2, s * 0.45, 0.03], 0.01, material="FrameDark"))               # long sills on the rails
    for k in range(5):
        bed.append(rbox([0.06, 0.04, BH - 0.1], [x0 + 0.35 + k * 0.7, s * (BW / 2 + 0.018), 0.06 + BH / 2], 0.01, material="BedPaint"))  # side ribs
    bed.append(rbox([0.1, 0.045, 0.12], [0.055, s * (BW / 2 + 0.0025), 0.06 + BH - 0.07], 0.012, material="FrameDark"))  # tailgate hinge knuckles
bed.append(rbox([0.12, 0.3, 0.1], [3.19, 0, 0.01], 0.012, material="FrameDark"))                 # hoist lug under the floor
P.append(part("bed", bed, PIV, "BedPaint", parent="frame",
              hinge={"axis": [0, 1, 0], "min_deg": -45, "max_deg": 0, "default_deg": 0}))
P.append(part("tailgate", [rbox([0.05, BW - 0.02, BH - 0.06], [-0.025, 0, -(BH - 0.06) / 2], 0.012, material="BedPaint")],
              [0.0, 0, 0.06 + BH - 0.03], "BedPaint", parent="bed",
              hinge={"axis": [0, 1, 0], "min_deg": 0, "max_deg": 100, "default_deg": 0}))

CYL = [{"name": "hoist", "from": "frame", "from_point": [-1.2, 0, 0.36], "to": "bed", "to_point": [3.2, 0, -0.02],
        "radius": 0.08, "bore": 0.12, "rod": 0.08, "lever": "tip",
        "barrel_material": "FrameDark", "rod_material": "Chrome", "fitting_material": "Steel"}]

save(OUT + "/truck_machine.json", {"materials": M, "parts": P, "cylinders": CYL, "condition": 0.15})
save(OUT + "/truck_game.json", {
    "id": "dump_truck_single", "name": "Single-Axle Dump Truck", "kind": "wheeled", "controls": "truck", "shelf": "truck",
    "price": 98000, "fuel_tank_l": 280,
    "bodies": {"Chassis": {"mass_kg": 6200, "parts": ["frame"]}, "Bed": {"mass_kg": 1800}, "Tailgate": {"drawn": True, "parts": ["tailgate"]}},
    "com": [0.35, 0.0, 1.05],
    "machine": {
        "engine": {"power_w": 190000, "peak_torque_nm": 1000, "peak_rpm": 1400, "max_rpm": 2300, "idle_rpm": 700},
        "gears": [6.0, 3.6, 2.2, 1.4, 1.0, 0.78], "reverse": 6.0, "final_drive": 5.3,
        "brake_nm": {"front": 9000, "rear": 12000}, "park_brake_nm": 12000,
        "max_steer_deg": 38, "drag_area": 6.0, "road_speed_limit_kmh": 100,
        "suspension": {"static_front": 0.1, "static_rear": 0.1, "damping": 0.35, "travel": 0.15, "tyre_deflection": 0.03, "wheel_inertia": 10},
    },
    "cylinders": {"hoist": {"bore": 0.12, "rod": 0.08, "lever": "tip"}},
    "system_pressure": 18000000, "pump_flow": 0.0012,
    "seat": {"point": [1.35, 0.45, 1.55], "camera": [1.4, 0.45, 2.2], "exit": [1.3, 1.5, 0.0]},
    "wheels": [
        {"part": "wheel_fl", "axle": "front", "steer": True},
        {"part": "wheel_fr", "axle": "front", "steer": True},
        {"part": "wheel_rl", "axle": "rear", "driven": True},
        {"part": "wheel_rr", "axle": "rear", "driven": True},
    ],
    "lamps": [
        {"point": [2.91, 0.6, 1.2], "kind": "head", "name": "HeadL"},
        {"point": [2.91, -0.6, 1.2], "kind": "head", "name": "HeadR"},
        {"point": [-2.85, 0.85, 0.85], "aim": [-1, 0, 0], "kind": "tail", "name": "TailL"},
        {"point": [-2.85, -0.85, 0.85], "aim": [-1, 0, 0], "kind": "tail", "name": "TailR"},
        {"point": [1.3, 0.0, 2.56], "aim": [0, 0, 1], "kind": "beacon", "name": "Beacon"},
    ],
    "places": {"BED_Floor": {"point": [-2.85, 0.0, 1.07], "body": "Bed"}},
    "sheet": {"bed": {"node": "BED_Floor", "body": "Bed", "length": 3.25, "width": 2.2, "height": 0.8, "tail_lip": 0.05,
                      "tip": {"pin": "PIN_Bed", "lever": "tip", "max_deg": 45, "tail_open_deg": 6, "control": "hold"},
                      "tailgate": {"body": "Tailgate", "max_deg": 100, "swing": "free", "locked": False}}},
    "estimated": ["bodies", "com", "machine", "system_pressure", "pump_flow"],
})
print("ok")
