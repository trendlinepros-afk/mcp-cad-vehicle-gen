---
title: Hydraulic pumps and valves
tags: [hydraulics, pump, valve, joystick, pilot, swivel, relief]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: Gear and piston pumps, the main control valve, pilot joysticks, relief and load-holding valves, and the swivel joint on swing machines, with where each sits and how it looks.
---

# Hydraulic pumps and valves

## How it works

### Pumps

A pump makes **flow**, not pressure. Pressure only builds when something resists the flow.

- **Gear pump**: two meshing gears in a close-fitting housing carry oil around the outside of the gears from inlet to outlet. Each turn moves a fixed volume. It is cheap, tough and tolerant of dirt, and it works up to about 20-25 MPa. Used for pilot supply, fan drives, steering and brakes on small machines, and the main circuits of backhoe loaders and smaller loaders.
- **Axial-piston pump, variable displacement**: 7-9 pistons sit in a rotating cylinder block and run against a tilted swashplate. The tilt angle sets how far each piston travels, so it sets the flow per turn. A regulator changes the angle according to load-sense pressure, a power limit and operator demand. Rated to 35-45 MPa. This is the main pump on excavators, large loaders, dozers and graders.
- **Tandem or double pump**: two piston pumps on one shaft in a single housing. A small gear pilot pump is often bolted to the back as well. On excavators each pump feeds about half the valve block, and the flows can join for fast boom-up. A **power limiter** shares the engine power between the two so the engine does not stall.

The pump bolts to the **flywheel housing** at the rear of the engine through a flexible coupling, or is driven from a **pump drive gearbox** (PTO) that powers several pumps side by side. On loaders and dozers the pumps often hang from the torque-converter or transmission housing.

### Main control valve (MCV)

A cast-iron block with one **spool section** for each function (boom, stick, bucket, swing, travel left/right, auxiliary). Each spool slides in a bore. Moving it one way connects pump to port A and port B to tank; moving it the other way does the reverse. The block also contains the main relief, port reliefs, anti-cavitation checks, load checks and regeneration passages.

### Pilot controls

The operator's **joysticks** and travel pedals are small pressure-reducing valves. Moving a lever sends 0-4 MPa of pilot oil, in proportion to the lever angle, to the end cap of a spool in the main valve, and that moves the spool. Thin pilot hoses (6-10 mm) run from under the cab floor to the valve. Newer machines use electric joysticks driving solenoid valves on the block. Backhoe loaders and small machines may still use direct mechanical lever linkages.

### Relief and load-holding valves

- **Main relief**: caps system pressure and protects the pump.
- **Port (circuit) reliefs**: cap the pressure in one cylinder line when an outside load shocks the actuator, for example when the bucket hits a rock.
- **Load-holding / pipe-burst valves**: stop the boom or stick from dropping if a hose bursts. They are small blocks bolted **directly onto the cylinder port** on the barrel, so a burst line downstream cannot release the load. Many regions require them for lifting duty.
- **Counterbalance valves**: on motors and on cylinders that carry loads that tend to run away.
- **Check valves and shuttles**: route LS signals and stop backflow.

### Swivel joint (centre joint, rotary manifold)

On a 360° machine the upper structure must turn without limit, so the oil going to the travel motors cannot run through ordinary hoses. The swivel joint is a vertical **spindle** fixed to the upper frame, turning inside a **housing** fixed to the undercarriage centre (or the other way round). Grooves around the spindle, with seals between them, keep each passage separate: usually forward/reverse for each travel motor, a drain, a pilot line for the two-speed shift and sometimes a dozer-blade circuit. Electrical slip rings may sit on top.

## What it looks like

- **Piston pump**: a dark cast housing (natural cast grey, black or body colour) about 250-450 mm long on a 20 t excavator, with a bell-shaped mounting flange at the engine end and the regulator housings sticking out. Large four-bolt flange ports (SAE-style split flanges) hold thick suction and pressure lines. The suction hose is the fattest line on the machine, 75-100 mm across.
- **Gear pump**: a compact aluminium or cast block with a flat body, about 100-200 mm long, with two ports on opposite sides.
- **Main control valve**: a long, slab-shaped block made of stacked sections, about 400-700 mm × 200-300 mm × 150-250 mm on a mid excavator. Each spool section has a rounded end cap with a small pilot hose on both ends. A thick mat of hoses comes off the top or front. On excavators it sits on the upper frame **beside the boom foot, on the right-hand side, between the cab and the engine bay** under a service cover. On wheel loaders it sits in the front frame near the loader tower, or under the cab. On dozers it often sits on top of the tank or behind the cab. Natural grey cast iron, often oily and grimy.
- **Joysticks**: a pair of short grip handles on top of the armrest consoles on either side of the operator seat, with rubber boots at the base and thumb buttons on top.
- **Swivel joint**: a vertical cylinder 150-300 mm across in the middle of the swing bearing, seen from under the machine or through the centre of the track frame. Banjo-style hose fittings stick out around its lower housing at several heights, and hoses run outward to each travel motor.

## How it moves and connects

The pump is fixed rigidly to the engine. A pressure line runs from the pump to the valve inlet. A tank return runs from the valve to the cooler, filter and tank. Pairs of service lines run from each valve section to its actuator, through steel tubes along the boom and stick and through hoses at every joint. On swing machines the travel and blade lines leave the valve, drop through the swivel joint, then run along the inside of the track frame to the motors. The swivel spindle turns with the upper structure; the housing is held still by a stopper lug on the car body.

## Typical numbers (approximate)

| Item | Range |
|---|---|
| Piston pump displacement, 20 t excavator | 2 × 100-120 cm³/rev |
| Pump speed | 1600-2200 rpm (engine speed or geared) |
| Gear pilot pump | 10-20 cm³/rev, 3-5 MPa |
| Valve sections, excavator | 8-10 |
| Valve sections, loader | 2-4 (lift, tilt, auxiliary) |
| Pilot hose OD | 10-16 mm |
| Swivel joint passages | 4-8 |
| Load-holding valve block | ~80-150 mm cube on boom cylinders |

## Modelling checklist

- A pump unit at the rear of the engine, with the suction hose running to the tank and the pressure hose(s) running to the valve.
- A valve block in the right place, with many hoses leaving it and spool end caps on both ends.
- A joystick on each armrest in the cab; travel levers and pedals in front of the seat on tracked machines.
- On 360° machines: a swivel joint centred on the swing axis, connecting to the travel motor lines.
- Load-holding valve blocks bolted to the boom (and often stick) cylinder barrels at the head-end port.

## Common mistakes in 3D models

- Drawing the pump as a separate box away from the engine. It is driven by the engine and bolted to it.
- Leaving out the swivel joint and running hoses straight from the upper structure to the tracks.
- A valve block with no hoses, or with only two.
- Joysticks shaped like car gear levers. Real ones are short grips about 150 mm tall on armrests.
- Putting the main valve in the counterweight area. It sits near the boom foot so the boom hose runs stay short.
