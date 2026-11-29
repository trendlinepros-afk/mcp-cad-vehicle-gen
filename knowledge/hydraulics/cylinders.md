---
title: Hydraulic cylinders
tags: [hydraulics, cylinder, actuator]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: Anatomy, sizing, forces, mounting and the visual details of the double-acting cylinders that move almost every implement on heavy machines.
---

# Hydraulic cylinders

## How it works

A double-acting cylinder is a steel tube (the **barrel**) closed at one end by the **base / cap end**. Inside it slides a **piston** fixed to a **rod**. The rod leaves the barrel through the **gland / head** at the other end. Oil pumped into the **cap (head) end** pushes the piston and extends the rod. Oil pumped into the **rod end** retracts it.

- **Push force (extend)** = p × A_bore, where A_bore = π·D²/4.
- **Pull force (retract)** = p × (A_bore − A_rod). It is always smaller, usually 40-70 % of the push force.
- **Extend speed** = Q / A_bore. **Retract speed** = Q / (A_bore − A_rod), which is faster.

Naming warning: "head end" can mean the gland end on some drawings and the cap end on others. In this article **cap end** means the closed base and **gland / rod end** means the end where the rod comes out.

**Cushions**: a tapered spear or collar on the piston enters a small pocket near the end of stroke. That throttles the escaping oil and slows the piston so it does not slam into the end cap.

### Worked example

A boom lifted by **2 cylinders, 120 mm bore, at 35 MPa**:
A = π × 0.060² = 0.01131 m². F = 35 × 10⁶ × 0.01131 ≈ **396 kN per cylinder**, about 792 kN for the pair (≈ 80 t-force). With an 85 mm rod, the rod-side area is 0.01131 − 0.00567 = 0.00564 m², so the pull force is about 197 kN each.

### Sizing geometry

- **Bore** D: the inside diameter of the barrel.
- **Rod** d: usually 0.5-0.75 × D. Long cylinders that push get thicker rods so they do not buckle.
- **Stroke** S: how far the rod travels.
- **Retracted length** L_min, measured pin centre to pin centre = stroke + dead length. Dead length is the gland length, piston width, cap thickness and the two eye half-heights, roughly 0.3-0.6 × S for implement cylinders or about 1.2-2.5 × D.
- **Extended length** L_max = L_min + S.
- **Stroke ratio** L_max / L_min is usually about **1.6-2.0**, and never above roughly 2.0 for a plain single-stage cylinder, because the rod must keep enough overlap inside the barrel. If a design asks for more, it needs a different geometry or a telescopic cylinder (as on dump body hoists).

## What it looks like

- **Barrel**: a smooth cylindrical tube, painted the machine body colour or black. Its outside diameter is about bore + 20-40 mm.
- **Rod**: a bright, polished **hard-chrome** shaft with a mirror finish. It is only visible on the part that sticks out. In use it often has a band of dust or oil film near the gland.
- **Gland / head**: a thicker collar at the rod end of the barrel, usually bolted on with a ring of 8-16 socket-head bolts or screwed in. It holds a **rod wiper** (a black rubber lip) where the rod enters.
- **Cap end**: a welded end cap, rounded or flat, carrying the **base eye**: a thick boss with a bore across it, or a **clevis** (fork).
- **Rod eye**: a forged eye welded or threaded onto the end of the rod, holding a pressed-in **bushing** or spherical bearing. A **grease nipple** points outward from the eye boss.
- **Ports**: two welded port blocks on the barrel, one near each end. Each has a square four-bolt flange or a threaded boss. A load-holding valve may be bolted onto the cap-end port.
- **Return pipe**: the gland-end port is fed by a **steel tube that runs along the outside of the barrel**, held by 1-3 clamps welded to the barrel. That way both hose connections end up close together near the cap end, where they flex less. This is a very typical detail on excavator boom, stick and bucket cylinders.
- Optional parts: a rod guard (a steel sheet shield over the rod on bucket cylinders), and a dust boot or bellows on some dozer and grader cylinders.

## How it moves and connects

A cylinder is a **two-force member**: it has a revolute pin joint at each eye and only pushes or pulls along the line between the two pin centres. It mounts between two **lugs or brackets**, each a pair of parallel plates with bored and bushed holes, or a single plate fitting into the cylinder's clevis. A pin passes through lug, bushing and eye and is locked by a retainer bolt or plate.

- The **barrel swings** about the base pin. The **rod slides along the cylinder axis and swings with the barrel**.
- In a model, the barrel's local axis must always point at the far pin centre. Rod position = base pin + axis direction × (current length − rod-eye offset). Animate it as "look-at" plus a prismatic slide. Never rotate the rod on its own.
- Hoses attach to the ports near the base end and must loop to the fixed structure with enough slack for the barrel's full swing.
- Excavator boom cylinders: the base mounts low on the upper frame in front of the boom foot, and the rod pushes on a boss part-way along the boom. Stick cylinder: the base sits on top of the boom and the rod goes to the top of the stick. Bucket cylinder: the base sits on the stick and the rod goes to the H-link / side-link joint.

## Typical numbers (approximate)

| Machine / function | Bore (mm) | Rod (mm) | Stroke (mm) |
|---|---|---|---|
| 20 t excavator boom (×2) | 120-140 | 85-100 | 1100-1400 |
| 20 t excavator stick | 135-150 | 95-105 | 1500-1700 |
| 20 t excavator bucket | 115-130 | 80-90 | 1000-1150 |
| 3-4 m³ wheel loader lift (×2) | 140-180 | 80-110 | 700-1000 |
| Wheel loader tilt | 160-220 | 90-120 | 500-700 |
| Mid dozer blade lift (×2) | 100-130 | 60-80 | 1100-1400 |
| Backhoe-loader dipper/boom | 90-120 | 50-70 | 700-1100 |
| Grader steering, lean | 50-80 | 30-45 | 150-400 |

Working pressure: 20-38 MPa depending on machine (see fundamentals). Rod surface: hard chrome 20-50 µm thick.

## Modelling checklist

- A barrel, a gland collar with bolt ring, a visible chrome rod, a rod eye and a base eye or clevis.
- Two ports, plus a return tube along the barrel feeding the gland-end port when the hoses meet at the base.
- Grease nipples on both eye bosses.
- Pin centres placed exactly on the lug bores. Cylinder length at rest within the L_min to L_max range.
- Stroke ratio of 2.0 or less. Rod diameter clearly smaller than the barrel OD, typically 55-75 % of bore.
- Hose loops from the ports to the frame, sized for full articulation.
- Paint and finish: barrel painted, rod chrome, rubber wiper dark.

## Common mistakes in 3D models

- A rod sticking out further than the barrel is long, i.e. a stroke ratio over 2. Physically impossible.
- The rod and barrel turning about separate centres so they come apart or pass through each other.
- A rod the same diameter as the barrel, or a painted rod.
- Eyes not lined up with the lug holes, or no pin through them.
- The barrel at the moving end and the rod at the frame end, when the real layout is the other way. Check reference photos: on most excavator and loader cylinders the barrel base is on the more fixed member.
- No hoses, or hoses ending in mid-air at the barrel.
- Leaving out the gland collar, so the cylinder looks like a plain telescoping tube.
