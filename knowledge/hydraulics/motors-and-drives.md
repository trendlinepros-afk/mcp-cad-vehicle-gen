---
title: Hydraulic motors and drives
tags: [hydraulics, motor, swing, travel, final_drive, planetary, hydrostatic]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: How hydraulic motors, planetary reductions, swing bearings and track final drives produce rotation, and how they look and sit on the machine.
---

# Hydraulic motors and drives

## How it works

A hydraulic motor is a pump run backwards: oil under pressure turns a shaft.

- **Torque** T = p × V / (2π), where V is displacement per revolution (m³/rev). A 150 cm³/rev motor at 30 MPa gives about 716 N·m before losses.
- **Speed** n = Q / V. 200 L/min into 150 cm³/rev gives about 1330 rpm.

Hydraulic motors run fast with modest torque, so almost every motor drives a **planetary gear reduction** that gives large torque at low speed.

**Motor types.**
- *Axial-piston (swashplate or bent-axis)*: compact, efficient, high speed. Used for swing and travel. Variable or two-step displacement gives two travel speeds ("rabbit / turtle").
- *Radial-piston*: low speed and high torque, sometimes without a gearbox. Used in some wheel hubs and winches.
- *Gear / orbital*: small auxiliary drives, fans and attachments.

### Swing drive (excavators and other 360° machines)

1. A **swing motor** stands vertically on the upper frame with its shaft pointing down.
2. Under it, a **swing reduction gearbox** with two planetary stages (ratio roughly 15:1 to 30:1 overall in the box) turns a small **pinion**.
3. The pinion meshes with the **ring gear**, which is cut into the inner race of the **swing bearing (slewing ring)** and bolted to the undercarriage car body.
4. The swing bearing is a large ball or roller bearing with two races. The outer race bolts to the upper frame; the inner race and its gear bolt to the car body. Its pinion-to-ring ratio is about 8:1 to 12:1.
5. A spring-applied, oil-released **swing parking brake** sits inside the motor. Swing relief and anti-cavitation valves on the motor head cushion starts and stops.

Because the pinion is anchored to the upper frame and walks around the fixed ring gear, the upper structure turns.

### Travel drive (tracked machines)

Each track has a **travel motor** bolted to the rear of the track frame. It drives a **final drive**, a 2-3 stage planetary hub with a total ratio of roughly 40:1 to 100:1 or more, whose rotating housing carries the **sprocket**. The motor's static part bolts to the track frame; the hub, sprocket and housing turn around it. There is a parking brake (multi-disc, spring-applied) inside, and a counterbalance or brake valve on the motor head. Excavators steer by driving the two motors at different speeds or directions.

Dozers use a raised (high-drive) or in-line sprocket. Modern dozers drive the sprockets either through a hydrostatic system (one pump and one motor per side) or through a torque converter and power-shift transmission with steering clutches or a differential, ending in the final drives.

### Hydrostatic drives

A **closed-loop** variable pump feeds a variable or fixed motor. Moving a single control moves the pump swashplate through zero, which gives smooth forward and reverse with no gear shifts and dynamic braking. Used on dozers, compact track loaders, some small wheel loaders, rollers and the auxiliary drives of graders and haulers. Large wheel loaders, haul trucks and graders usually use mechanical drivelines (torque converter, power-shift transmission, axles with hub planetary reductions) instead. Some hybrids drive a hydrostatic unit in parallel with the mechanical path.

Fans: many machines drive the cooling fan with a hydraulic motor on the radiator shroud, which lets the fan run at a variable speed or in reverse.

## What it looks like

- **Swing motor and gearbox**: a vertical stack 400-800 mm tall on a 20 t excavator. A cast motor head with hose ports on top and a cylindrical gearbox below, 200-350 mm across with a bolted flange. It sits on the upper deck **just behind or beside the boom foot**, often near the swivel, and is usually hidden under a cover or the cab floor. Seen from below, its pinion engages the ring gear.
- **Swing bearing**: a flat ring roughly 1.0-1.5 m across on a 20 t machine (2-4 m on large ones), 100-200 mm high. A circle of bolts goes into the upper frame on top and the car body below. Teeth are usually on the inner race and hidden; a grease bath cover may be visible. In side views it shows as a thin dark band between the car body and the upper frame.
- **Travel motor and final drive**: a short, drum-shaped hub at the rear end of each track frame, 450-700 mm across on a 20 t excavator. Concentric rings: the outer rotating housing with a ring of bolts holding the sprocket, a flat end cover with drain and fill plugs, and on the inner side the motor with a sheet-steel guard over its hoses. The sprocket teeth sit in the track links. Housing in black or body colour.
- **Hydrostatic pumps**: like the piston pumps in pumps-and-valves.md, bolted in pairs to the engine.

## How it moves and connects

- The swing motor housing is fixed to the upper frame. The pinion turns. The ring gear is fixed to the undercarriage. The swing axis is vertical through the bearing centre, and it is the same axis as the swivel joint.
- The final drive's fixed part is the track frame. The rotating part is the hub, housing and sprocket, which turns about a horizontal axis across the machine. The track wraps the sprocket.
- Motor hoses on travel motors come from the swivel joint along the inside of the track frame, usually in a protected channel, and enter the motor from inboard.

## Typical numbers (approximate)

| Item | Range |
|---|---|
| Swing speed, excavator | 9-13 rpm (mid), 5-8 rpm (large) |
| Swing torque, 20 t excavator | ~60-75 kN·m |
| Swing bearing diameter, 20 t | ~1.0-1.5 m (bolt circle) |
| Travel speed, excavator | 3-6 km/h (low/high) |
| Travel speed, dozer | 5-12 km/h |
| Final drive ratio | ~40:1 to 100:1+ |
| Drawbar pull, 20 t excavator | ~180-220 kN |
| Sprocket teeth | ~20-25 (often in bolt-on segments) |

## Modelling checklist

- On 360° machines: a swing bearing ring between the upper frame and the car body, centred on the swing axis.
- A swing motor and gearbox (vertical cylinder) on the upper frame, offset from the centre.
- A travel motor and final drive hub at each track end with the sprocket bolted on. Excavators have the sprocket at the rear (motor end); idlers have no motor.
- A protective guard over the travel motor hoses.
- A pivot for the upper structure exactly on the bearing axis. The sprocket rotation axis exactly at the hub centre.

## Common mistakes in 3D models

- The upper structure pivoting about the wrong point (the cab centre or the model origin) instead of the swing bearing axis.
- No visible gap or ring between the upper frame and the car body.
- Sprockets drawn as plain discs with no hub or final drive housing.
- Putting the drive sprocket at the idler end, or giving both ends identical hubs.
- Wheels or sprockets turning about an axis that is not their geometric centre.
- Leaving out the travel motor guard, or showing hoses dangling outside the track frame.
