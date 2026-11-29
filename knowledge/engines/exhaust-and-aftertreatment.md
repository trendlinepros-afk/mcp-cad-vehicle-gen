---
title: Exhaust and aftertreatment
tags: [engine, exhaust, dpf, scr, def, muffler, emissions]
applies_to: [all]
summary: The exhaust path from manifold through DOC, DPF, SCR and muffler to the stack, plus DEF tanks and heat shields, and how they appear on machines and in photos.
---

# Exhaust and aftertreatment

## How it works

1. **Exhaust manifold.** Collects gas from each cylinder and leads it to the turbine of the turbocharger.
2. **Diesel oxidation catalyst (DOC).** A honeycomb ceramic coated with precious metals. It oxidises carbon monoxide and hydrocarbons, and helps the DPF regenerate.
3. **Diesel particulate filter (DPF).** A wall-flow ceramic that traps soot. It **regenerates** by burning off the soot at about 550-650 °C, either passively or with extra fuel dosing.
4. **Selective catalytic reduction (SCR).** **Diesel exhaust fluid (DEF)**, a urea-water solution, is sprayed into the gas through a dosing injector. A mixing section follows, then the SCR catalyst, where ammonia converts NOx into nitrogen and water. An **ammonia slip catalyst** often follows.
5. **Muffler (silencer).** A chamber with baffles. On newer machines the aftertreatment canisters themselves deaden the sound, so a separate muffler may be missing.
6. **Tailpipe or stack.** Releases the gas, usually upward and above head height.

Older or lower-emission-tier machines, and those built for less regulated markets, have only a manifold, a turbo, a muffler and a stack. Small engines below about 19 kW often have no aftertreatment at all. Mid machines may have a DOC only, or a DOC and a DPF. Current-tier machines over about 56 kW typically have a DOC, a DPF and SCR.

## What it looks like

- **Manifold and downpipe.** Cast iron, rust-brown to dark grey, or wrapped in a quilted stainless heat blanket. A flexible bellows section (corrugated stainless) isolates the engine's vibration.
- **Aftertreatment module.** One or two cylinders or a rectangular box, 250-450 mm in diameter and 600-1,200 mm long on mid machines. It is bare stainless (dull silver turning to straw and brown with heat), or painted silver or black, wrapped in a perforated heat shield, with V-band clamps between sections and temperature and pressure sensor wires plugged in. It is usually under the hood, above or beside the engine.
  - *Excavators*: on top of the engine, under the rear hood.
  - *Loaders*: on top of the engine compartment, under a raised section of the hood.
  - *Large trucks*: on the front deck, often behind or below the cab platform.
- **DEF tank.** A white or grey plastic tank (or a stainless one) of 20-80 L on mid machines and up to several hundred litres on large ones. It has a **blue filler cap**, a recognisable cue in photos. It sits near the fuel tank filler, usually on a step or a side platform at ground-reachable height. A small heated pump unit and insulated lines run to the dosing injector.
- **Muffler.** A cylinder or oval drum, 200-400 mm in diameter (up to 600 mm on large machines), painted black (heat-resistant paint) or aluminised steel.
- **Exhaust stack shapes.**
  - *Straight round pipe*: 75-150 mm on mid machines, up to 250 mm on large ones.
  - *Straight pipe with a 45° or "bull-nose" cut end.*
  - *Pipe with a curved elbow*: the tip points rearward or sideways, away from the cab.
  - *Pipe with a hinged rain cap*: a round flapper that the gas pressure blows open and gravity closes. It looks like a little lid tilted up at 20-60° when running and flat when off.
  - *Stack with a perforated guard sleeve or a wire guard*, to stop people touching it.
  - *Diffuser outlet*: newer machines with a DPF and SCR often have a short, wide, flattened outlet or a grille-type diffuser almost flush with the hood. It mixes in fresh air to lower the temperature, so there is no tall stack.
  - *Twin stacks*: V-engines and large machines.
  - *Aspirator tube*: a small pipe from the pre-cleaner joins the stack and uses exhaust flow to pull dust from the pre-cleaner.
- **Colours and stains.** Pipes are black to rusty brown, with a stainless tip that is heat-tinted gold or blue. Older machines have soot around the outlet and on the hood behind it. Machines with a DPF are much cleaner.

## How it moves and connects

- The stack is rigidly mounted to the engine or the module and passes through a **hood boot** or an oversized opening with a rubber or metal collar, so the engine can move independently of the hood.
- The rain cap pivots on a horizontal hinge. In a game, animate it opening in proportion to engine load and fluttering at idle.
- The exhaust gas leaves at 200-600 °C. Heat shimmer and occasional dark smoke appear under load on older machines, and light white vapour during a cold start.
- Mufflers and the module hang on brackets with rubber isolators or slip joints.

## Typical numbers

| Machine | Stack diameter | Stack height above hood |
|---|---|---|
| Mini excavator | 40-60 mm | 0-150 mm (often a side outlet under the hood) |
| 20 t excavator | 100-130 mm | 150-500 mm |
| Mid wheel loader | 100-150 mm | 300-700 mm |
| Large dozer | 150-200 mm | 500-900 mm |
| Haul truck | 2 × 200-300 mm or deck-level diffusers | — |

- Machine-mounted stacks typically end above cab-roof level on dozers and loaders where they are tall, and below it on excavators.
- DEF consumption is about 3-6 % of fuel volume. The DEF tank holds 25-50 % of the fuel tank's volume.
- Heat shields stand 10-25 mm off the hot surface.

## Modelling checklist

- Identify the stack and outlet shape precisely from the photos: diameter, tip angle, any rain cap, any guard.
- Place the stack directly above the hidden exhaust path, typically above the turbo or aftertreatment on the side of the hood.
- Add a collar or boot where the stack passes through the hood.
- Model the rain cap as a separate part with a hinge pivot so it can be animated.
- If the machine is current-tier, include a DEF tank with a blue cap near the fuel filler, and consider a diffuser outlet instead of a tall stack.
- Heat shields: perforated sheet wrapped around pipes where they are exposed.
- Materials: heat-tinted stainless at the tip, matte black paint on the muffler, soot gradient on and around the outlet.

## Common mistakes in 3D models

- A chrome "truck-style" stack on an earthmoving machine. Real ones are matte, rusty or heat-tinted.
- Stack coming straight out of the cab roof, or in front of the operator's line of sight with no reason.
- Rain cap modelled as a fixed solid cone, or missing on a machine that clearly has one.
- Stack too thin (a 50 mm pipe on a 300 kW machine) or too thick.
- A current-tier machine with a tall sooty stack, or an old machine with a blue-cap DEF filler.
- No clearance between the stack and the hood opening.
- Exhaust outlet pointing at the cab, steps or pre-cleaner.
