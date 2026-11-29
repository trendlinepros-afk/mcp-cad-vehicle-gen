---
title: Hydraulic fundamentals
tags: [hydraulics, pressure, flow, power, oil, tank, filter, cooler]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: How mobile-machine hydraulics turn engine power into force and motion, and what the tank, filters and cooler look like and where they sit.
---

# Hydraulic fundamentals

## How it works

**Pascal's law.** Pressure applied to a confined liquid acts equally in every direction. A pump pushes oil into a closed space (a cylinder or motor). The oil cannot compress much, so the pressure rises until it is high enough to move the load. Pressure is set by the load. Flow is set by the pump.

**The three core relations** (SI units: Pa, m², m³/s, N, m/s, W):

- **Force = pressure × area**: `F = p · A`. A cylinder with 0.01 m² of piston area at 30 MPa pushes 300 kN.
- **Speed = flow ÷ area**: `v = Q / A`. The same cylinder fed 150 L/min (0.0025 m³/s) extends at 0.25 m/s.
- **Power = pressure × flow**: `P = p · Q`. 30 MPa × 0.0025 m³/s = 75 kW. Real systems lose 10-25 % of this to friction, leakage and throttling, and the loss turns into heat.

Handy shortcut: kW ≈ bar × L/min ÷ 600. Rotary version: motor torque = p × displacement ÷ 2π, and shaft speed = Q ÷ displacement.

**A large area gives more force but less speed for the same flow.** That is why a bucket cylinder is fat and a fast steering cylinder is thin. It is also why a cylinder retracts faster than it extends: the rod side has less area.

**Open loop vs closed loop.**
- *Open loop*: the pump draws from a vented tank, sends oil through a control valve to the actuator, and the return oil goes back to the tank. Used for almost all implement circuits (boom, stick, bucket, blade, lift and tilt) and often for excavator swing.
- *Closed loop*: the pump outlet goes straight to a motor and the motor outlet goes straight back to the pump inlet. A small charge pump tops up leakage. Direction and speed change when the pump swashplate tilts. Used for hydrostatic travel drives (dozers, compact loaders, some graders) and some swing drives.

**Load sensing (LS).** A signal line carries the highest actuator pressure back to the pump controller. The pump then makes just enough flow at a pressure a fixed margin above the load (the margin is often 1.5-3 MPa). Little flow is wasted over the relief valve, so the machine runs cooler and uses less fuel. Pressure-compensated valve sections share flow between several functions running together.

**Regeneration.** When the boom or stick falls under its own weight, oil leaving the rod end of the cylinder can be sent back into the head end instead of to the tank. This speeds up the motion and saves pump flow. Many excavator stick-in and boom-down circuits use it. Some machines also store energy from the swing or boom in accumulators.

**Heat.** Every throttling loss heats the oil. Oil should run at roughly 45-80 °C, and much hotter oil breaks down and leaks past seals. A hydraulic oil cooler, which is an air-to-oil radiator, gets rid of the heat.

## What it looks like

- **Hydraulic tank**: a welded steel box, usually rectangular, sometimes with sloped or curved faces to follow the bodywork. Excavators often carry it on the upper deck on the right-hand side, behind the cab and next to the fuel tank, under a hinged service hood. Loaders often hang it on a side of the rear frame or fit it inside the front of the rear frame. Dozers often put it behind the cab or inside a fender. Look for a sight glass (a small round or oblong window with a level mark), a breather cap, a filler cap, a bolted lid for the return filters and a drain plug at the bottom. It is painted body colour or black.
- **Filters**:
  - *Return filters* sit inside the tank under a round bolted cover on top.
  - *Pressure or pilot filters* are cylindrical canisters 60-150 mm across, bolted to a bracket near the pump.
  - *Suction strainers* sit inside the tank and cannot be seen.
- **Cooler**: a thin finned core 30-60 mm deep that sits flat against or beside the engine radiator in the cooling package, often stacked with the charge-air cooler. You see a dark grid behind a perforated grille or side door.
- **Accumulators**: small black or painted steel spheres or bottles, 100-200 mm across, mounted near the valve block (for pilot supply) or on the boom (for ride control).

## How it moves and connects

The path is engine, then pump, then main control valve, then hoses and tubes, then actuators, then back through the valve, cooler and filter to the tank. The tank sits low or level with the pump inlet so oil flows to the pump easily, and the pump is bolted directly to the engine flywheel housing. On swing machines (excavators) the tank, pump, valve and cooler all ride on the rotating upper structure. Oil reaches the undercarriage through a swivel joint at the centre of rotation.

## Typical numbers (approximate)

| Item | Typical range |
|---|---|
| Main system working pressure, excavators | 30-38 MPa (300-380 bar) |
| Wheel loaders, dozers implement circuits | 20-30 MPa |
| Backhoe loaders, graders | 18-25 MPa |
| Main relief settings | ~1-3 MPa above working; power-boost up to ~38 MPa |
| Pilot pressure | 3-5 MPa |
| Hydrostatic drive loop | up to 40-45 MPa |
| Pump flow, 20 t excavator | 2 × 200-230 L/min |
| Pump flow, 3-4 m³ wheel loader | 200-350 L/min total |
| Hydraulic tank volume | 60-300 L on mid-size machines; much larger on mining machines |
| Oil temperature, normal | 45-80 °C |
| Line velocity guide | suction < 1.2 m/s; return ~3 m/s; pressure 5-7 m/s |

## Modelling checklist

- A hydraulic tank with sight glass, filler/breather cap and filter cover, placed where the machine type normally carries it.
- A cooler in the cooling package, visible through the grille or cooling door.
- Pump(s) at the rear of the engine, with suction and pressure hoses running toward the tank and valve.
- Every actuator connected by two lines (one for each direction), except single-acting functions.
- On swing machines: a centre swivel joint linking the upper structure to the undercarriage.
- Accumulators where the machine type uses them (pilot circuit, ride control).

## Common mistakes in 3D models

- Cylinders with no hoses or tubes at all, as though they were driven by magic.
- A tank that is too small: on a 20 t excavator it is roughly the size of a large suitcase or bigger.
- Putting the tank on the counterweight or in the boom. Tanks sit on the main frame or deck.
- Leaving out the cooler, or drawing it as a separate external box. It belongs in the radiator stack.
- One hose per cylinder. Double-acting cylinders need two.
- Hydraulic lines crossing the swing centre without a swivel joint, so they would twist off.
