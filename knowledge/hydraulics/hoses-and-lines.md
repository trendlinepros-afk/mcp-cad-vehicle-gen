---
title: Hydraulic hoses and lines
tags: [hydraulics, hose, tube, fittings, routing, clamps]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: Rigid steel tubes and flexible hoses, how they are routed across joints and clamped, the fittings used, typical sizes per circuit and how they look on real machines.
---

# Hydraulic hoses and lines

## How it works

Oil travels between the pump, valve and actuators through two kinds of conductor:

- **Rigid steel tubes (lines, pipes)**: seamless steel tube bent to shape and used along parts that do not move relative to each other, such as along the boom, along the stick, across the frame and on the dozer push arms. They are cheaper, last longer, carry heat away and look tidy. They are held by clamp blocks so they do not vibrate.
- **Flexible hoses**: rubber hoses with one to six layers of steel wire braid or spiral, wrapped in a tough rubber cover. They are used **wherever two parts move relative to each other**: at every pin joint the oil crosses, between a cylinder and its frame, between the main frame and an oscillating axle, and across the articulation joint of loaders and haulers. They also soak up vibration at the pump.

The rule: **run a tube along each rigid member and a hose across each joint.** On an excavator boom, the hoses leave the valve, cross the boom foot in a loose bundle, connect to tubes running up the boom, cross the boom-stick joint as hoses, connect to tubes along the stick, and cross to the bucket cylinder as short hoses.

**Routing rules for hoses.**
- Never twist a hose along its length. It must flex in a single plane.
- Keep the bend radius above the minimum: roughly **5-10 × the hose OD**, depending on construction. High-pressure spiral hose needs the larger figure.
- Leave enough length for the full motion range plus about 2-4 % shrinkage under pressure. No hose should go tight at either end of travel.
- Do not let hoses rub on edges or each other. Use protective sleeves (nylon spiral wrap or woven fabric sleeves), clamps and spacers.
- Hoses crossing a joint pass **close to the pivot axis**, so the change in length stays small.
- Keep hoses away from exhaust heat. Where needed, add heat sleeves or a steel shield.

## What it looks like

- **Hoses**: matte black rubber, sometimes with a printed white or yellow stripe along the length. They hang in gentle catenary curves or S-loops and are gathered into **bundles** of 2-6 held by bolted clamp blocks (often black plastic or rubber in a steel bracket). Over the **boom foot** of an excavator there is a characteristic thick fan or bundle of hoses arcing from the valve area up onto the boom. Near the boom-stick joint, hoses form looped arcs that rise above the joint.
- **Steel tubes**: smooth round pipes painted the same colour as the boom (or black). They run in parallel pairs or groups of 3-4 along the top or sides of the boom and stick, held by **clamp blocks** every 0.5-1.0 m (a split clamp of two halves held by bolts on a welded tab), and end in square flange blocks or threaded adapters where the hoses join.
- **Hose ends (fittings)**: crimped steel ferrules, about 40-80 mm long and bright zinc-plated or dull steel, then a hex nut or a flange head.
  - *JIC 37° flare*: a hex swivel nut. Common on small and medium lines.
  - *ORFS (O-ring face seal)*: a hex nut with a flat face seal. Widely used for medium pressure because it does not leak.
  - *Four-bolt split flange*: a square or rectangular clamp with 4 bolts. Used for large and high-pressure lines such as pump outlets, cylinder ports and main valve ports.
  - Pilot and drain lines use small hex fittings.
- **Protective features**: spiral wrap (black or orange), bolted steel guards on the travel motor and stick hoses, and abrasion sleeves.
- **Quick couplers**: auxiliary hydraulics for attachments end in coupler stubs with caps, near the stick tip or loader tower.

## How it moves and connects

- At each joint the hose ends are fixed to the two parts. The hose must form a loop whose length stays roughly constant as the joint turns. Put the attachment points on either side of the pivot and near the axis.
- Cylinder hoses: a fixed point on the frame or boom, a loop, then the cylinder port near the base. The loop must allow for the cylinder's full swing angle.
- Articulation joints on loaders and haulers: hoses cross the hinge near the vertical pivot axis, looping between the frame halves, and stay roughly balanced at full lock either side.
- In a 3D model, give a moving hose either a spline driven between the end points (re-evaluated on animation) or a few chain segments. A static mesh only works if that joint never moves.

## Typical numbers (approximate)

| Circuit | Hose ID | Note |
|---|---|---|
| Pump suction | 50-100 mm | low pressure, thick and soft-looking |
| Main pressure / work lines (20 t excavator) | 19-32 mm (¾-1¼ in) | 4-6 wire spiral |
| Loader lift and tilt | 25-38 mm | |
| Return lines | 25-50 mm | |
| Pilot lines | 6-10 mm | thin, often bundled |
| Case drain | 10-16 mm | |
| Steel tube OD on boom/stick | 25-42 mm | wall 3-6 mm |

Hose OD is roughly ID + 10-20 mm. Minimum bend radius is roughly 5-10 × OD (example: a 40 mm OD hose has a minimum radius of about 200-400 mm). Clamp spacing on tubes is about 0.5-1.0 m. Working pressure rating is up to about 42 MPa for spiral hose.

## Modelling checklist

- Tubes along rigid members, hoses across every joint. Two lines (A and B) per double-acting actuator.
- A hose bundle over the excavator boom foot running from the valve area onto the boom.
- Hose loops at the boom-stick joint and to the bucket cylinder.
- Clamp blocks on tubes, and hose bundle clamps.
- Fittings at hose ends: crimped ferrule plus hex or flange.
- Loader: tubes along the lift arms or tower, and hoses across the articulation joint.
- Bend radius plausible. No sharp kinks. Hoses do not pass through solid geometry at any pose.

## Common mistakes in 3D models

- Hoses as straight cylinders running taut between two points, or kinked into sharp angles.
- No slack at joints, so the hose would tear when the boom moves.
- Steel tubes crossing a pivot, which would break at the first movement.
- Thin, spaghetti-like hoses. Main work lines on a 20 t machine are roughly the thickness of a wrist.
- Hoses floating with no clamps, or clamps with no hoses.
- Every hose the same diameter. Pilot, work, return and suction lines should differ clearly.
- Hoses passing through steel plates, or clipping the boom when it moves.
