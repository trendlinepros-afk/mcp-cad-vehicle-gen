---
title: Joints and pins
tags: [kinematics, pin, bushing, lug, revolute, slewing_ring, grease]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: Pin joints, bushings, lugs and bosses, retainers, grease points and slewing rings, and how to place pivots exactly at pin centres so models move correctly.
---

# Joints and pins

## How it works

Almost every moving connection on a heavy machine is a **revolute (hinge) joint** made by a hardened steel **pin** passing through bored holes in two parts. One part rotates about the pin's axis relative to the other. That gives one degree of freedom.

- **Pin**: a solid, induction-hardened, chromed or ground steel shaft, often with a cross-drilled grease passage.
- **Bushing**: a replaceable sleeve pressed into the bore of the moving part (or both parts) so the expensive structure does not wear. Steel, bronze or composite. A **thrust washer or shim** between faces controls side play.
- **Lug / boss**: the structural part that holds the pin. A *boss* is a thick ring (a tube section) welded through or onto a plate. A *lug* is a plate with a reinforced, rounded end and a hole. A clevis is two parallel lugs with the mating part's single boss between them.
- **Retainer**: stops the pin from walking out or turning. Options are a bolt through the pin and boss (a cross bolt), a retainer plate bolted to the boss face that engages a flat or groove on the pin, a snap ring, or a collar with a set bolt. Often one end of the pin has a head or flange plate and the other a retainer.
- **Grease point**: a grease nipple on the boss or the pin end feeds grease to the bushing. Many machines group these into **remote grease banks** (a plate of several nipples with small lines) or use automatic lubrication systems with thin tubes running to each joint.
- **Seals**: dust seals or O-rings at the bushing ends keep grit out.

**Slewing ring (swing bearing).** A very large rolling bearing that allows unlimited rotation about one axis while carrying axial load, radial load and tipping moment. It is used under the upper structure of excavators and cranes and under the circle of some graders (which often use a sliding circle with wear strips instead). See motors-and-drives.md.

**Other joint types seen on machines.**
- *Spherical plain bearings* (a ball in a socket) in the eyes of cylinders and links that see misalignment: steering cylinders, loader tilt links, articulation pins.
- *Oscillation pivots*: a large horizontal pin or trunnion bearing that lets an axle or the rear frame roll side to side (loaders, haulers, graders).
- *Prismatic joints*: cylinder rod in barrel, telescoping sections, and the grader moldboard sideshift rails.
- *Trunnions*: a cylinder mounted at its middle on two side stubs instead of eyes, common on dozer blade lift cylinders.

## What it looks like

- **Bosses**: thick, ring-shaped steel features standing slightly proud of the plate, OD about 1.6-2.2 × pin diameter, with a visible end face of the pin and either a bolt-on retainer plate or a cross bolt head.
- **Pin ends**: a flat circular face, sometimes with a small hex or grease nipple in the middle, and a small plate with 1-2 bolts locking it.
- **Clearances**: a visible gap of 1-5 mm between the faces of mating parts, often filled by shims.
- **Colour**: the pin end is bare metal or chrome, the bosses are body colour, the nipples are brass or zinc-coloured.
- **Excavator boom foot**: two large bosses on the upper frame (the boom foot brackets) with the boom between them.
- **Loader**: lift arm pins at the loader tower, the bellcrank pivot on the cross tube, and the bucket hinge pins with large bosses.

## How it moves and connects

- **The pivot origin of each moving part must be at the exact centre of its pin axis.** In a node hierarchy, put each child part's local origin on the parent's pin axis, rotate about that axis only, and keep the axis direction the same in both parts.
- Pin axes on a planar mechanism (boom, stick, bucket, loader arms) are all **parallel**, perpendicular to the machine's working plane. Excavator boom swing (on some compact machines) and steering use vertical pins.
- In a hierarchy of parent and child links, a closed loop (four-bar, cylinder) cannot be expressed as a simple tree. One link must be solved (computed) from the others. See linkages.md.
- Joint limits come from mechanical **stops** (blocks welded on the parts, which a model can show) or simply from the cylinder's stroke ends. Usually the cylinder sets the range.

## Typical numbers (approximate)

| Joint | Pin Ø (mm) | Typical range |
|---|---|---|
| 20 t excavator boom foot | 90-110 | boom ~-30° to +60° about horizontal (set by cylinder) |
| 20 t excavator boom-stick | 90-110 | stick ~ 100-130° total |
| 20 t excavator bucket pins | 70-90 | bucket ~ 160-180° total |
| Mid wheel loader lift arm pivot | 80-120 | arm ~ -40° to +45° |
| Bucket hinge, loader | 80-110 | rack-back ~45°, dump ~45-50° |
| Cylinder eyes | 50-100 | follow the linkage |
| Loader articulation (vertical) | 80-120 | ±35-45° steer |
| Rear axle oscillation | trunnion | ±10-15° |
| Swing bearing | — | 360° unlimited |
| Backhoe swing post (vertical) | 60-90 | ~180° total |

Grease interval for working pins is roughly every 10-250 operating hours, depending on the joint.

## Modelling checklist

- Every pivot has a pin with visible end faces, bosses/lugs on both parts, and a retainer plate or cross bolt.
- Child pivot exactly on the pin centre, rotating only about the pin axis.
- All axes parallel within a planar linkage.
- Visible grease nipples, or a remote grease bank with lines.
- Parts never interpenetrate across the motion range. Lug spacing leaves room for the moving boss.
- Clevis or single lug arrangement consistent on both sides of the joint.

## Common mistakes in 3D models

- Placing a pivot at the edge or middle of a part instead of at the pin centre, so the part slides off its mount as it rotates.
- Pins missing, so parts appear simply to touch or float.
- A boss that is visually off-centre from where the cylinder eye is.
- Pin axes slightly skewed between parts, which shows up as wobble during animation.
- Range limits that let parts pass through each other or past the cylinder's stroke.
- Oversized pins (thicker than the boss) or bosses barely larger than the pin.
