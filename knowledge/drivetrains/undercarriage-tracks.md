---
title: Undercarriage and tracks
tags: [drivetrain, undercarriage, tracks, sprocket, idler, rollers, animation]
applies_to: [excavator, dozer, compact-track-loader, crawler-crane, tracked-plant, drill-rig]
summary: Steel and rubber track systems, from chain links, pins, bushings and shoes to idlers, sprockets, rollers, track frames and adjusters, and what a game needs to animate them believably.
---

# Undercarriage and tracks

## How it works

A crawler undercarriage spreads the machine's weight over a long footprint and gives traction by laying down its own road.

- **Track chain.** Pairs of forged **links**, a left rail and a right rail, joined by hardened **pins** inside rotating or fixed **bushings**. Sealed and lubricated chains have oil sealed inside each joint.
- **Shoes (pads).** Steel plates bolted to each link pair with 4 bolts. The shoes carry the grousers that bite the ground.
- **Sprocket.** Driven by the final drive. Its teeth engage the bushings and pull the chain around. On larger machines the sprocket teeth are bolted-on **segments** (usually 3-5 teeth each).
- **Idler.** An undriven wheel at the opposite end, which guides the chain back around. It has a smooth tread with a centre flange that runs between the link rails.
- **Recoil spring and track adjuster.** The idler is on a yoke that slides fore and aft in the track frame. A **grease cylinder** pushes it outward to set tension: pump grease through a fitting to tighten, release grease to loosen. A heavy coil spring (or a nitrogen cylinder) behind it absorbs shocks when a rock jams between the chain and the sprocket.
- **Bottom (track) rollers.** Carry the machine's weight on the lower run of the chain. *Single-flange* and *double-flange* rollers alternate along the frame to keep the chain aligned.
- **Top (carrier) rollers.** Support the upper run of the chain to limit sag. There are usually 1-2 per side on excavators. Some machines use sliding pads instead. Small and some large machines have none, so the chain sags onto the frame or a guide.
- **Track frame.** A box-section beam on each side, holding the rollers, the idler and the final drive. Excavators join the two frames with a **centre frame (car body)** carrying the swing bearing. Dozers attach the frames with a pivot shaft and an **equaliser bar** so each track can oscillate.
- **Guards.** **Track roller guards** (a full-length bottom plate or individual guides) keep the chain on, and **sprocket and idler guards** keep debris out.

**Shoe types**
- **Single grouser**: one tall bar. Dozers, for maximum traction.
- **Double grouser**: two lower bars. Some excavators and loaders.
- **Triple grouser**: three low bars. The most common excavator shoe, and it turns more easily.
- **Swamp or LGP pads**: wide, triangular or trapezoid profile, for very soft ground.
- **Flat or street pads** and **rubber pads**: bolt-on or clip-on rubber blocks for paved surfaces.
- **Rubber tracks**: compact machines (mini excavators, compact track loaders, small dumpers) use a continuous moulded rubber belt with embedded steel cores and cords. The rubber tread pattern is outside, and lugs on the inside are driven by a sprocket with pin rollers.

## What it looks like

- **Colour.** The chain, rollers, sprocket and shoes are dark grey to black when new, quickly turning rust-brown and caked with dirt. Grouser edges and the sprocket tooth flanks shine where they wear against the ground and bushings. Track frames are usually black or in the machine colour.
- **Silhouette.**
  - *Excavators*: a long low oval, the sprocket at the rear (under the counterweight end when the upper structure faces forward), the idler at the front, 7-10 bottom rollers per side on 20 t machines and 1-2 carrier rollers.
  - *Dozers*: either a flat oval with a low sprocket, or a **triangle** (elevated sprocket high at the rear above the final drive, idlers at the front and rear on the ground).
  - *Compact track loaders*: low, with a rubber track running around a rear sprocket, a front idler and small bogie wheels.
- **Visible detail.** Link rails form a scalloped edge along the chain. Shoe bolts make 4 dots per shoe. The bushing ends are round bosses between links. The idler shows a central rim flange, and the adjuster sits in a cavity of the frame behind it. The grease fitting is behind a small access cover on the frame side.

## How it moves and connects

- **Motion.** The sprocket rotates and pulls the chain. The chain's upper run moves the opposite way to the machine's ground speed. The lower run is stationary relative to the ground while in contact. Each link articulates only as it wraps around the sprocket or idler. Rollers spin. The idler spins at a speed set by its own radius.
- **Sag.** Between carrier rollers or between idler and sprocket, the upper run hangs in a shallow curve: about 20-50 mm on excavators and more on rubber tracks. Looser tracks sag more and wave slightly when travelling.
- **Oscillation.** Dozer track frames pivot ±5-10°. On rough ground the lower run conforms over rocks between rollers, and the link pins articulate there too.
- **Steering.** Tracked machines skid-steer: one track slows or reverses. Shoes scrape sideways, leaving scuffed marks.
- **Game animation needs.**
  1. A spline path around the sprocket, the idler and the rollers, with links placed at fixed pitch along it.
  2. Link offset driven by the sprocket's angular velocity × pitch radius.
  3. Separate rotation of each roller and the idler, at the correct ratios.
  4. Optional dynamic sag and ground conformance on the lower run.
  5. A UV-scrolled texture is an acceptable low-LOD fallback.
  6. Mud and dirt particles at the sprocket and idler.

## Typical numbers

| Machine | Pitch | Links/side | Shoe width | Bottom rollers/side | Track gauge |
|---|---|---|---|---|---|
| Mini excavator (rubber) | 72-90 mm | 40-56 (lugs) | 230-400 mm | 3-5 | 1.0-1.8 m |
| 20 t excavator | 190 mm | 45-50 | 500-800 mm | 7-9 | 2.0-2.4 m |
| 35-50 t excavator | 215-230 mm | 48-54 | 600-900 mm | 8-10 | 2.6-2.9 m |
| Mid dozer | 200-215 mm | 38-42 | 560-710 mm | 6-7 | 1.9-2.1 m |
| Large dozer | 240-320 mm | 40-45 | 610-915 mm | 7-8 | 2.3-2.8 m |

- Grouser height: single grouser on large dozers 70-100 mm, triple grouser on excavators 20-35 mm.
- Sprocket: about 9-13 teeth, or in segments.
- Idler diameter: about 0.5-1 m on mid machines.
- Travel speed: 2-6 km/h for excavators, up to 11 km/h for dozers.

## Modelling checklist

- Count the rollers and identify sprocket and idler positions from side photos.
- Measure pitch from known shoe width and link count, or derive it from track length / link count.
- Build one link-plus-shoe unit and instance it along the path. Keep shoe overlap (one shoe slightly overlaps the next) and gaps.
- Model sprocket teeth that mesh with bushing positions. Add segment bolts on large sprockets.
- Add the idler with its centre flange, the adjuster cavity, the grease access cover, roller guards and the front and rear guards.
- Model the carrier rollers and add visible sag between them.
- Rubber tracks: continuous tread blocks, inside drive lugs, small rollers. No visible links.
- Apply wear: polished grouser tips and sprocket flanks, mud packed between the rollers.

## Common mistakes in 3D models

- The sprocket on the wrong end, or both ends drawn as sprockets.
- The track as a solid rubber belt on a steel-track machine, or vice versa.
- Perfectly straight upper run with no sag on a machine with no or few carrier rollers.
- Links that do not wrap around the sprocket and idler at the right pitch, with gaps or overlaps.
- Too few or too many bottom rollers, or rollers floating above the chain.
- Grousers facing the wrong way, or all shoes perfectly clean.
- No idler or adjuster, so the frame ends with a rounded cap.
- Animating the whole track as one rotating object instead of moving links along a path.
