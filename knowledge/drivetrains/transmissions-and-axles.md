---
title: Transmissions and axles
tags: [drivetrain, transmission, axle, hydrostatic, powershift, final-drive, brakes]
applies_to: [wheel-loader, dozer, haul-truck, articulated-dump-truck, grader, backhoe, telehandler, excavator]
summary: Hydrostatic, torque-converter and powershift drivetrains, transfer cases, drive shafts, axles with planetary hubs, differentials, final drives and brakes, and how they look under a machine.
---

# Transmissions and axles

## How it works

**Hydrostatic drive.** An engine-driven variable-displacement pump sends oil to one or more hydraulic motors. Changing the pump's swash angle varies speed and direction continuously, with no gear shifts.
- Used on skid steers, compact track loaders, compact wheel loaders, telehandlers, small dozers, all tracked excavators (with travel motors in the final drives), and many pavers and rollers.
- Some loaders use a two-speed motor or a hydrostatic-mechanical split (power-split) transmission for higher speed.

**Torque converter plus powershift.** A torque converter is a fluid coupling with an impeller, a turbine and a stator. It sits between the engine flywheel and the transmission, multiplies torque at stall and lets the engine keep running when the machine is stalled against a pile.
- The **powershift transmission** behind it uses hydraulically clamped multi-plate clutches, either on countershafts or in planetary gear sets, to change gear under load. Typically 3-4 forward and 3 reverse on loaders, 6-8 forward on trucks.
- A **lock-up clutch** gives a direct drive at speed.
- Used on mid and large wheel loaders, dozers, articulated and rigid haul trucks, graders and backhoes.

**Transfer case / drop box.** Splits output to the front and rear axles. It is often integrated in the transmission housing as a drop box that lowers the output to drive-shaft height. Some have a front-axle disconnect, or an inter-axle differential (articulated trucks).

**Drive shafts.** Tubular steel shafts with **universal joints** (cross-and-yoke) at each end and a **slip spline** to accommodate length changes. Articulated machines add a centre-bearing-supported shaft through the articulation joint.

**Axles.**
- A rigid **banjo** or cast housing contains a **differential** (bevel ring-and-pinion with spider gears) and two half-shafts out to the wheel ends.
- At each wheel end a **planetary final drive (planetary hub)** reduces speed 4:1 to 7:1, so the shafts carry less torque.
- Differentials can be *open*, *limited-slip* (clutch packs), or *locking* (dog clutch or a hydraulically engaged lock, operator- or automatically controlled).
- Loaders usually have a fixed (rigid) front axle and an oscillating rear axle that pivots ±10-15° on a trunnion.
- Graders use a tandem drive: chain cases on each side, each driving two wheels.

**Final drives on tracked machines.**
- Excavators: a hydraulic travel motor with a planetary gearbox is bolted to the track frame and turns the sprocket directly.
- Dozers: drive passes through the transmission, a steering unit (clutch-brake or differential steering), then bevel gears, out to elevated or low-mounted planetary or spur final drives at the sprockets.

**Brakes.**
- *Wet multi-disc brakes*: oil-immersed, inside the axle at the wheel ends or beside the differential. The most common type, and invisible from outside.
- *Dry disc or calliper brakes*: smaller machines and parking brakes on the drive shaft or transmission output.
- *Spring-applied, hydraulically released parking brakes.*
- *Retarders on trucks*: hydraulic or electric.

## What it looks like

- **Transmission.** A cast-iron or aluminium housing, ribbed, painted to match the frame (usually black or dark grey) or in the machine colour. Mounted behind or below the engine, with oil filters, a dipstick tube, hydraulic control valve blocks with harness plugs, and cooler lines. Roughly 0.7-1.5 m in each dimension on mid loaders.
- **Drive shafts.** 75-200 mm diameter tubes, often black, with visible U-joint crosses and bolted flange yokes. Sometimes covered by a guard (a U-channel or perforated sheet), especially at the articulation.
- **Axles.** A heavy horizontal housing spanning between the wheels. The central differential bulge (a "pumpkin") is usually toward the front or rear face, with a ring of bolts. Tubes taper toward the wheel ends.
  - *Planetary hubs*: a large drum or bell at each wheel, with a ring of studs and nuts for the rim and a central cap with a drain/fill plug, often marked with a level line.
  - Colour is typically black, or the frame colour.
  - Loader front axles are bolted solidly to the front frame with thick mounting pads. Rear axles hang on a trunnion pivot with a big pin parallel to the machine's length.
- **Ground clearance.** Under the axle centre it is usually 400-550 mm on mid loaders. Look for the axle bulge in side photos, below and between the wheels.
- **Tracked final drives.** A large round housing at the sprocket hub. Excavators have it at the rear of each track frame with a travel motor (with hoses) inboard. Dozers have it high at the rear (elevated-sprocket designs give a triangular track shape) or low at the rear (oval track).
- **Brakes.** Mostly hidden. Smaller machines show a drum or disc on the drive shaft.

## How it moves and connects

- Wheels rotate with the planetary hub. The hub cap spins with them (some caps are stationary on wheel-motor trucks).
- Drive shafts spin at 2-8 times wheel speed. In animation they turn much faster than the wheels.
- Oscillating rear axles tilt side-to-side over uneven ground. Articulated machines steer by bending the frame at a central hinge, ±35-45°. The drive shafts pass through the hinge.
- Rigid-frame machines (trucks, graders, backhoes) steer with front stub axles on king pins and tie rods.
- Tandem chain cases on graders rock on a central pivot.
- Speeds: loaders 0-40 km/h, articulated trucks up to 50-60 km/h, rigid haul trucks 50-65 km/h, dozers 0-11 km/h.

## Typical numbers

| Item | Compact | Mid | Large / mining |
|---|---|---|---|
| Axle housing width (excluding wheels) | 1.0-1.6 m | 1.8-2.5 m | 3-5 m |
| Planetary hub diameter | 250-350 mm | 400-600 mm | 700-1,200 mm |
| Drive shaft diameter | 60-90 mm | 100-150 mm | 150-250 mm |
| Wheel nuts per hub | 8-10 | 12-20 | 24-40+ |
| Final drive ratio (hub) | 3:1-5:1 | 4:1-6:1 | 5:1-7:1 |

## Modelling checklist

- Pick the drivetrain from the machine type: hydrostatic for compact and tracked excavators, torque converter plus powershift for mid and large wheel and dozer machines.
- Wheeled machines: model each axle as a housing with a centre bulge, planetary hubs, studs and nuts, and mounting pads (rigid front) or a trunnion (oscillating rear).
- Add drive shafts with U-joints between the transmission and each axle wherever they are visible from the side or below.
- Articulated machines: hinge pins (upper and lower), steering cylinders (two, one per side), and a drive shaft through the joint.
- Tracked machines: a sprocket hub with a final-drive housing, and a travel motor with hoses on excavators.
- Rig pivots: wheel spin about the hub axis, rear axle oscillation, the articulation hinge, and steering knuckles.

## Common mistakes in 3D models

- Wheels attached directly to the frame with no axle housing or hub.
- Planetary hubs missing, so the wheels look like car wheels with a small cap.
- Front and rear axles both oscillating, or steering by wheel angle on an articulated machine.
- Drive shafts passing through solid frame members, or missing at the articulation.
- Axle centre bulge placed at the very bottom, cutting ground clearance to near zero.
- Shiny polished axle housings. They are painted and usually coated in mud.
- A dozer sprocket drawn at the front, or an excavator travel motor placed at the idler end.
