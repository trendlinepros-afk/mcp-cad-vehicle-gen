---
title: Cooling and air intake
tags: [engine, cooling, radiator, fan, air-filter, intake]
applies_to: [all]
summary: The stacked cooling package, fans, grilles and louvres, and the air intake chain from pre-cleaner to filter housing, and how each one appears on a machine.
---

# Cooling and air intake

## How it works

A diesel machine rejects roughly as much heat through its coolers as it delivers as useful work. Several heat exchangers are grouped into one **cooling package** with a single fan pulling or pushing air through all of them.

- **Radiator.** Cools the engine coolant (water and glycol, 85-100 °C). It has a core of flat tubes and thin fins between a top and a bottom tank, or side tanks.
- **Charge-air cooler (CAC).** An air-to-air core that cools the compressed intake air coming from the turbo.
- **Hydraulic oil cooler.** Cools return oil from the hydraulic system. It is large on excavators, where the hydraulic heat load is close to the engine's.
- **Transmission/axle oil cooler.** Found on loaders, dozers and trucks. Sometimes a small oil-to-water cooler on the engine instead.
- **A/C condenser.** A thin core for the cab air conditioning, usually the front-most layer.
- **Fuel cooler.** Sometimes fitted, small.

The cores are either **stacked** (one behind another, air passing through all of them in series) or **side-by-side** (cores arranged around a box, each getting fresh air). Side-by-side packages run cooler and are easier to clean, and are common on newer machines.

**Fans.**
- *Engine-driven*: belt-driven from the crank, often with a viscous clutch.
- *Hydraulic*: a hydraulic motor drives the fan, so the fan speed follows the actual temperature and the package can sit away from the engine.
- *Reversing*: a variable-pitch or reversing motor blows backwards for a few seconds periodically to blast dust and chaff out of the cores. It is common on loaders, agricultural machines and waste handlers.
- *Electric*: used on small machines and electric/hybrid units.

**Air intake chain.** Outside air goes into a **pre-cleaner**, then the **air filter housing** (primary and safety elements), then the turbo compressor, the CAC and the intake manifold.
- The pre-cleaner spins the incoming air so heavy dust is thrown out. Some have a clear **dust bowl**. Others have powered ejector fans, or an exhaust-driven aspirator tube that sucks the dust out.
- A **restriction indicator** (a small gauge that pops red) shows when the filter needs changing.

## What it looks like

- **Cores.** Dark grey or black aluminium or copper-brass fin blocks, 50-150 mm thick each. Seen through a grille they read as a fine dark mesh with horizontal or vertical tube lines. The tanks are plastic (black) or welded aluminium, with hose spigots and clamps.
- **Fan and shroud.** 4-12 blades, black or yellow plastic or steel, inside a round **shroud** (a sheet-steel or plastic ring). Usually a mesh **fan guard** sits in front.
- **Grilles and louvres.**
  - *Perforated sheet*: round or hex holes, 5-10 mm.
  - *Expanded metal or woven mesh.*
  - *Stamped louvres*: parallel angled slats, pointing down or backwards to shed rain and stop debris being thrown at people.
  - *Bar grilles*: heavy, on dozers and mining machines.
- **Where the grilles go.** Grilles cover where air **enters** and where it **exits**, and on a real machine these are never the same area.
  - *Excavators*: the cooling package sits at one end of the transverse engine, so there is a large grille on one side door of the upper structure and an exhaust-air grille on the other side or on top.
  - *Wheel loaders*: rear grille behind the cab, at the very back of the machine above the counterweight. Air often exits upward or sideways.
  - *Dozers*: a large front radiator guard with heavy bars or a perforated plate ahead of the engine. Side louvres along the hood.
  - *Haul trucks*: a big front radiator grille between the headlights.
  - *Telehandlers and compact loaders*: side or rear perforated panels.
- **Air intake parts.**
  - *Pre-cleaner*: a mushroom-shaped cap or a cylinder with a clear plastic bowl, 120-250 mm in diameter, sticking 150-400 mm up through the hood. Usually just ahead of or beside the exhaust stack.
  - *Filter housing*: a horizontal cylinder of black plastic or painted steel, 200-450 mm in diameter and 400-800 mm long, with clamp latches on the end cap, a rubber dust valve (a "duckbill") pointing down, and a hump hose to the turbo. Usually mounted under the hood. On some machines it is mounted outside on the fender or a cab-side bracket.
  - *Mining machines*: twin housings, or snorkel-style intakes with hoods facing backwards.

## How it moves and connects

- The fan spins at 1,000-2,500 rpm. In a render or game it reads as motion blur behind the guard.
- Hydraulic fans slow down at idle. Reversing fans briefly spin backwards.
- Hoses join the cores to the engine: radiator top hose and bottom hose, two large CAC pipes (75-150 mm bore) with rubber humps and clamps, and hydraulic cooler hoses with steel crimped ends.
- A **coolant expansion tank** (translucent white plastic or steel, with a pressure cap) sits at the highest point. Sight glasses show the levels.
- Swing-out or tilt-out cores and hinged grille doors allow cleaning. Model a hinge line along one edge.

## Typical numbers

- Radiator frontal area: mini machines 0.1-0.25 m², 20 t excavator 0.5-0.8 m², large loader 1.2-2 m², ultra-class truck 4-6 m².
- Fan diameter: 300-500 mm (compact), 650-900 mm (mid), 1,000-1,500 mm (large), up to about 2 m (mining trucks).
- Stack depth (all cores): 200-500 mm.
- Grille opening ratio: 40-60 % open area.
- Pre-cleaner height above hood: 150-400 mm. Bowl about 150-250 mm in diameter.
- Air filter element: about 250-400 mm diameter on mid machines.

## Modelling checklist

- Locate the cooling package from the photos: find the biggest grille. Air goes in on one face and out on another.
- Put dark core geometry (or a dark recessed plane with a fin normal map) behind every grille, so the grille never shows sky or an empty void.
- Model a fan shroud and a fan behind the radiator, with blades visible through gaps where the photos show them.
- Grilles: perforated or louvred panels set into a frame with a rim of 20-40 mm. Louvres angle away from the operator and bystanders.
- Pre-cleaner and stack: two separate cylinders on top of the hood. The pre-cleaner is the shorter, wider one, with a cap or bowl.
- Add the filter housing (under the hood, or external if visible), with the clamp latches and duckbill dust valve.
- Expansion tank and fill caps near the top of a service door.

## Common mistakes in 3D models

- Grilles that open into nothing, or onto a bright interior.
- The same grille pattern for inlet and outlet, and in the wrong places (for example on the cab side away from the engine).
- Louvres pointing upward, where they would catch rain and debris.
- Fans with no shroud, or shown in front of the radiator when the photos show a pusher layout (or the other way round).
- Pre-cleaner modelled as a second exhaust stack, or left out entirely.
- Cores rendered as shiny metal. They are dark, matte and usually dusty.
- Cooling grille far too small for the machine's power class.
