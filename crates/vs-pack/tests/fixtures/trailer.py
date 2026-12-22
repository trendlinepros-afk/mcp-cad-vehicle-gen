"""A tandem-axle dump trailer, designed part by part (acceptance machine 3)."""
import sys
sys.path.insert(0, sys.argv[1])
from common import *

OUT = sys.argv[2]
M = [
    mat("Paint", [0.08, 0.08, 0.09], roughness=0.45, wear=0.5),
    mat("BedPaint", [0.1, 0.1, 0.11], roughness=0.5, wear=0.9),
    mat("Steel", [0.5, 0.5, 0.52], finish="bare_steel", metallic=0.9, roughness=0.35),
    mat("Chrome", [0.92, 0.92, 0.92], finish="chrome", metallic=1.0, roughness=0.08),
    mat("TyreRubber", [0.05, 0.05, 0.05], finish="rubber", roughness=0.9),
    mat("TailLens", [0.8, 0.05, 0.05], finish="glass", opacity=0.6, roughness=0.05),
]
P = []
R = 0.37
YW = 0.88
AX = (-0.7, -1.55)
RAIL_Z0, RAIL_Z1 = 0.55, 0.71

f = []
for s in (1, -1):
    f.append(rbox([4.35, 0.1, RAIL_Z1 - RAIL_Z0], [-0.275, s * 0.5, (RAIL_Z0 + RAIL_Z1) / 2], 0.012))   # rails x -2.45 .. 1.9
    f.append(tube([1.85, s * 0.5, 0.63], [3.0, 0, 0.58], 0.05, material="Paint"))                      # tongue (A-frame)
    f.append(rbox([0.1, 0.13, 0.13], [-2.43, s * 0.5, 0.64], 0.012, material="Steel"))                 # bed hinge brackets
    f.append(rbox([0.03, 0.08, 0.07], [-2.455, s * 0.45, 0.6], 0.01, material="TailLens"))             # tail lamps in the rail ends
for x in (-2.3, -1.1, 1.75):
    f.append(rbox([0.1, 0.9, 0.14], [x, 0, 0.63], 0.012))                                              # cross members
f.append(rbox([0.1, 1.04, 0.14], [-0.55, 0, 0.63], 0.012))                                             # hoist cross member, behind the pin
for s in (1, -1):
    f.append(prof([[-0.6, 0.62], [-0.5, 0.62], [-0.24, 0.32], [-0.24, 0.26], [-0.36, 0.26], [-0.6, 0.5]], 0.03, [0, s * 0.105, 0], edge=0.006, smooth=False))  # hoist hanger plates
for x in AX:
    f.append(rbox([0.12, 1.6, 0.1], [x, 0, R], 0.02))                                                  # axles
    for s in (1, -1):
        f.append(rbox([0.8, 0.08, 0.14], [x, s * 0.5, 0.485], 0.02, material="Steel"))                 # leaf springs .415 .. .555
f.append(rbox([0.22, 0.14, 0.12], [3.08, 0, 0.55], 0.02, material="Steel"))                            # coupler
f.append({"shape": {"type": "sphere", "radius": 0.025}, "position": [3.15, 0, 0.5], "material": "Steel"})  # its latch
# Side-wind jack on the tongue: outer tube, crank, foot.
f.append(cyl(0.04, 0.6, [2.6, 0.2, 0.6], axis="z", material="Steel", fillet=0.006))                   # outer tube .3 .. .9
f.append(rbox([0.06, 0.14, 0.06], [2.6, 0.27, 0.86], 0.01, material="Steel"))                         # crank housing
f.append(cyl(0.028, 0.3, [2.6, 0.2, 0.17], axis="z", material="Steel", fillet=0.005))                 # inner leg .02 .. .32
f.append(cyl(0.09, 0.02, [2.6, 0.2, 0.01], axis="z", material="Steel", fillet=0.005))                 # foot
P.append(part("frame", f, [0, 0, 0], "Paint"))

def wheel(name, x, s):
    o = 1 if s > 0 else -1
    tyre = lathe([[0.24, -0.11], [0.31, -0.115], [0.36, -0.1], [0.37, -0.06], [0.37, 0.06], [0.36, 0.1], [0.31, 0.115], [0.24, 0.11]], [0, 0, 0], material="TyreRubber")
    rim = lathe([[0, -0.08], [0.24, -0.08], [0.24, 0.09], [0, 0.09]], [0, 0, 0], material="Steel")
    hub = cyl(0.07, 0.05, [0, o * 0.1, 0], axis="y", material="Chrome", fillet=0.008)
    return part(name, [tyre, rim, hub], [x, s * YW, R], "TyreRubber", parent="frame")

for k, x in enumerate(AX):
    for s, side in ((1, "l"), (-1, "r")):
        P.append(wheel(f"wheel_{k + 1}{side}", x, s))

PIV = [-2.45, 0, RAIL_Z1]
BL, BW, BH = 4.0, 1.98, 0.6
bed = [rbox([BL, BW, 0.05], [BL / 2, 0, 0.085], 0.01, material="BedPaint"),                            # floor .06 .. .11
       rbox([0.07, BW, BH], [BL + 0.035, 0, 0.06 + BH / 2], 0.012, material="BedPaint")]               # front wall
for s in (1, -1):
    bed.append(rbox([BL, 0.05, BH], [BL / 2, s * (BW / 2 - 0.025), 0.06 + BH / 2], 0.012, material="BedPaint"))
    bed.append(rbox([BL, 0.12, 0.06], [BL / 2, s * 0.5, 0.03], 0.01, material="Paint"))                # sills on the rails
    for k in range(5):
        bed.append(rbox([0.06, 0.04, BH - 0.1], [0.4 + k * 0.8, s * (BW / 2 + 0.018), 0.06 + BH / 2], 0.01, material="BedPaint"))
    bed.append(rbox([0.1, 0.045, 0.12], [0.055, s * (BW / 2 + 0.0025), 0.06 + BH - 0.07], 0.012, material="Steel"))  # tailgate knuckles
bed.append(rbox([0.12, 0.3, 0.1], [3.89, 0, 0.01], 0.012, material="Paint"))                         # hoist lug under the floor
P.append(part("bed", bed, PIV, "BedPaint", parent="frame", hinge={"axis": [0, 1, 0], "min_deg": -45, "max_deg": 0, "default_deg": 0}))
P.append(part("tailgate", [rbox([0.05, BW - 0.02, BH - 0.06], [-0.025, 0, -(BH - 0.06) / 2], 0.012, material="BedPaint")],
              [0.0, 0, 0.06 + BH - 0.03], "BedPaint", parent="bed", hinge={"axis": [0, 1, 0], "min_deg": 0, "max_deg": 100, "default_deg": 0}))

CYL = [{"name": "hoist", "from": "frame", "from_point": [-0.3, 0, 0.3], "to": "bed", "to_point": [3.9, 0, -0.02],
        "radius": 0.07, "bore": 0.1, "rod": 0.06, "lever": "tip",
        "barrel_material": "Paint", "rod_material": "Chrome", "fitting_material": "Steel"}]

save(OUT + "/trailer_machine.json", {"materials": M, "parts": P, "cylinders": CYL, "condition": 0.2})
save(OUT + "/trailer_game.json", {
    "id": "tandem_dump_trailer", "name": "Tandem-Axle Dump Trailer", "kind": "trailer", "shelf": "trailer", "price": 14500,
    "bodies": {"Chassis": {"mass_kg": 1100, "parts": ["frame"]}, "Bed": {"mass_kg": 700}, "Tailgate": {"drawn": True, "parts": ["tailgate"]}},
    "com": [-0.3, 0.0, 0.75],
    "machine": {"brake_nm": {"rear": 1800}, "park_brake_nm": 1800,
                "suspension": {"static_front": 0.05, "static_rear": 0.05, "damping": 0.3, "travel": 0.1, "tyre_deflection": 0.02, "wheel_inertia": 1.2}},
    "cylinders": {"hoist": {"bore": 0.1, "rod": 0.06, "lever": "tip"}},
    "system_pressure": 17000000, "pump_flow": 0.0006,
    "wheels": [{"part": f"wheel_{k}{side}", "axle": "rear"} for k in (1, 2) for side in "lr"],
    "places": {"HITCH_Ball": {"point": [3.15, 0.0, 0.5]}, "JACK_Side": {"point": [2.6, 0.2, 0.9]},
               "BED_Floor": {"point": [-2.45, 0.0, 0.82], "body": "Bed"}},
    "sheet": {
        "hitch": {"node": "HITCH_Ball", "type": "ball", "jack": "JACK_Side", "jack_m": 0.9},
        "bed": {"node": "BED_Floor", "body": "Bed", "length": 4.0, "width": 1.88, "height": 0.6, "tail_lip": 0.05,
                "tip": {"pin": "PIN_Bed", "lever": "tip", "max_deg": 45, "tail_open_deg": 6, "control": "hold"},
                "tailgate": {"body": "Tailgate", "max_deg": 100, "swing": "free", "locked": False}},
    },
    "estimated": ["bodies", "com", "machine", "system_pressure", "pump_flow"],
})
print("ok")
