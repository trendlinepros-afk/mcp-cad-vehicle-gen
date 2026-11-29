---
title: Electric and hybrid machines
tags: [engine, electric, hybrid, battery, diesel-electric, powertrain]
applies_to: [all]
summary: Battery-electric compact machines, diesel-electric haul trucks, hybrid swing energy recovery and cable-powered machines, and what changes visually compared with diesel.
---

# Electric and hybrid machines

## How it works

- **Battery-electric (BEV) compact machines.** Mini and midi excavators, compact wheel loaders, telehandlers, skid steers and small dumpers increasingly use a lithium-ion pack (typically 20-300 kWh). The pack feeds an inverter and one electric motor, which drives the existing hydraulic pump. Some machines use separate motors for drive and hydraulics, or electric linear actuators. Charging is by an onboard charger (AC, from a socket) or an external DC fast charger through a vehicle inlet.
- **Cable-electric (tethered) machines.** Large mining shovels, some excavators in quarries and tunnelling, and material handlers in ports and scrap yards run from a trailing medium-voltage cable (often 3.3-11 kV for mining, 400-690 V for smaller units). The cable is wound on a **cable reel** or handled by a separate cable carrier.
- **Diesel-electric drive.** Large haul trucks (roughly 150-400 t payload), some dozers and some loaders use a diesel engine that drives an **alternator or generator**. Power goes through rectifiers and inverters to **electric traction motors**, either in the rear axle housing or in the wheel hubs (wheel motors). Braking is **dynamic retarding**: the motors act as generators and the energy is burned in **resistor grids** cooled by a fan. Some trucks can also take power from an overhead **trolley line** through roof-mounted pantographs on uphill ramps.
- **Hybrid excavators.** Swinging the upper structure stores kinetic energy. A **hybrid swing** system uses an electric swing motor that regenerates when braking the swing and stores the energy in an ultracapacitor or battery bank, then reuses it to help the engine. Hydraulic hybrids store it in nitrogen accumulators instead. Engine size can be reduced 10-25 %.
- **Fuel-cell and hydrogen machines.** Still experimental or pilot. They are visually similar to a BEV, with extra tanks (hydrogen cylinders) and a stack in a box.

## What it looks like

**BEV compact machines**
- No exhaust stack, no pre-cleaner and typically a much smaller cooling grille. There is only a modest radiator for the battery and power electronics, and a hydraulic oil cooler.
- The engine compartment is replaced by battery modules. These are flat or blocky grey or black boxes with orange high-voltage cables. They are usually hidden under the same-shaped hood, because makers often keep the diesel body.
- A **charging inlet** behind a flip cover, with a status light, usually at the side or rear at waist height.
- Sometimes a slimmer counterweight, because the battery adds weight.
- Orange cable conduit (the high-voltage identification colour) is visible wherever wiring is exposed.
- Often accent markings or panels that identify it as electric. On a brand-free replica, keep only generic indications such as a plain colour accent, never brand graphics.

**Cable-electric machines**
- A **cable reel**: a large drum, 1-3 m in diameter on mid machines and up to 4-5 m on mining machines, mounted on the rear or side of the upper structure or the undercarriage. It is driven by a motor that keeps tension. A **slip-ring** housing sits on the axis.
- A cable guide arm or roller, and a thick black or orange cable (40-120 mm diameter) trailing on the ground.
- A **collector ring** at the centre of the swing bearing to pass power to the upper structure.
- No stack. Large electrical cabinets with louvred doors.

**Diesel-electric haul trucks**
- These keep a stack (or deck diffusers) and a large front radiator.
- A **resistor grid box** (retarder grid): a large rectangular housing with louvres or mesh, often on the upper deck beside or behind the cab, with one or two fan outlets. It can glow and blow hot air when retarding.
- A **control cabinet** (a large panel with doors) on the deck.
- Thick rear axle or wheel-motor housings with cooling ducts.
- Trolley-capable trucks carry **pantographs**: two folding arms on top of a raised frame at the front, reaching up to overhead wires.

**Hybrid excavators**
- Nearly identical to a diesel machine, with a slightly smaller grille.
- A capacitor or battery box under a panel, and orange cables between the box and the swing motor area.
- Brand graphics often say "hybrid". Remove them.

## How it moves and connects

- BEV machines move just like their diesel versions, but at rest there is no idle vibration, no exhaust shimmer and no fan noise unless cooling is needed.
- The cable reel turns as the machine travels or swings. It pays out and retrieves cable. Animate the reel's rotation to match the cable length change, and the guide arm so it follows the cable direction.
- Pantographs raise in 2-5 seconds when the truck reaches the trolley line, then follow the wire.
- Diesel-electric wheel motors drive each rear wheel. There is no visible drive shaft between the front and rear.

## Typical numbers

| Machine | Energy / power |
|---|---|
| Electric mini excavator (1.5-3 t) | 20-40 kWh, 10-25 kW motor |
| Electric midi excavator (5-10 t) | 40-300 kWh, 30-70 kW |
| Electric compact loader | 30-60 kWh |
| Cable-electric mining shovel | 1-4 MW connected |
| Diesel-electric haul truck | 1.5-3 MW engine, 2-4 traction motors |
| Hybrid excavator capacitor | 0.1-1 kWh (small, high power) |

- Battery packs are about 6-10 kg per kWh including enclosure.
- High-voltage system voltage is typically 300-800 V DC.
- Charging inlet is about 0.8-1.4 m above ground.
- Trailing cable for mining: 50-120 mm diameter, several hundred metres long.

## Modelling checklist

- Identify the power type from the photos: no stack plus a charging port means BEV. A drum with cable means cable-electric. A stack plus resistor grid box means diesel-electric.
- BEV: remove the stack and pre-cleaner, shrink the cooling grille, add a charging inlet with a hinged cover, and show orange cables where visible.
- Cable machine: model the reel with its axis, slip-ring housing, guide roller and a trailing cable segment. Rig them for rotation.
- Diesel-electric truck: resistor grid box with louvres and fans, a cabinet, and pantographs if trolley-equipped.
- Keep the body shapes of the diesel version unless the photos show a dedicated electric design.

## Common mistakes in 3D models

- Leaving a smoking exhaust stack on a battery machine.
- Adding a huge battery pack sticking out when the real design hides the cells inside the original hood.
- Green or blue high-voltage cables. High voltage is orange.
- Cable reels drawn without a cable, or a cable coming from nowhere.
- Assuming diesel-electric trucks have a drive shaft and differential at the rear.
- Copying "electric" or "hybrid" badges and brand slogans from the reference photos.
