---
title: Wear, dirt and weathering
tags: [materials, weathering, dirt, rust, wear, condition, texturing]
applies_to: [all]
summary: Where dirt, dust, mud, rust, paint chips, polished steel, oil weeping and faded paint appear on working machines, and how new, working, worn and derelict conditions differ.
---

# Wear, dirt and weathering

## How it works

Weathering is not random. It follows physics and use:

- **Gravity and water.** Water runs down and carries dirt into horizontal ledges, inside corners and the bottom edges of panels. Streaks run vertically from bolts, seams and openings.
- **Ground contact.** Tracks, tyres, buckets and blades throw mud upward and outward. The lower 0.5-1.5 m of a machine takes most of it.
- **Abrasion.** Steel that slides against soil, rock or other steel loses its paint immediately and polishes to bright metal. Hands and boots wear paint off handrails, steps and door handles.
- **Heat.** Exhaust parts discolour (gold, blue, brown) and rust quickly. Paint near the engine darkens.
- **Sunlight.** UV fades paint (especially yellows and reds, which shift paler and chalky). It fades decals and cracks rubber.
- **Fluids.** Hydraulic oil, grease and fuel weep from fittings and seals, attracting dust into dark gummy patches.

## What it looks like

**Mud and dirt**
- Heaviest on tracks, rollers and undercarriage, which are packed with soil between rollers and on the frame tops.
- Wheel wells and the fenders' undersides.
- The bucket and the lower arm.
- The lower rear corners and the counterweight bottom.
- The tops of tracks and axles, where it piles in a crust.
- Wet mud is dark and glossy. Dry mud is light, matte and cracked. Match the colour to the site's soil (ochre clay, grey quarry dust, black topsoil, red laterite).

**Dust**
- An even, light, desaturated film on all upward-facing surfaces: the hood top, roof, boom top and steps.
- Thicker in corners and around grilles, where airflow deposits it.
- Glass has wiper arcs: clean fans in the dust where the wiper sweeps.

**Polished steel**
- Bright, silvery, slightly scratched metal with an orange rust halo at the paint boundary, which appears within days if idle.
- Bucket teeth and adapters, cutting edges and side cutters, the bucket floor (wear marks lengthwise).
- Track grousers and the tips of shoes, sprocket teeth flanks, link rails, the idler tread.
- Dozer blade cutting edges and end bits, ripper tips.
- Exposed **cylinder rods**: chrome, shiny, clean where the wiper seal cleans them, with a grime ring at the seal.
- Pins at their ends.

**Paint chips and scratches**
- Bucket exterior, blade back and edges, counterweight corners, the lower edges of doors, and step edges.
- Chips are small, angular and grouped at edges, showing primer (red-oxide or grey) or bare metal with rust.

**Rust**
- On unpainted steel: tracks, rollers, links, exhaust pipes and fasteners. These go orange-brown within days of exposure.
- On painted structures, only where paint is broken.
- Rust streaks run down from damaged areas, bolts and weld seams.
- Severe rust (scaling, holes) appears only on derelict or long-neglected machines.

**Oil and grease**
- Dark, slightly glossy patches around hydraulic fittings, cylinder glands, swing-bearing seals, grease nipples (with a blob of grease squeezed out of every pin joint), and the engine bottom.
- Drip stains below the engine and hydraulic tank.

**Fading and soot**
- Large flat upward-facing panels fade most (hood top, roof, counterweight top). Sides fade less.
- Decals fade and peel at the corners and crack.
- Soot gathers on the stack tip and the hood just behind it on older machines.

## How it moves and connects

- Weathering is static, but on animated parts it must match the motion. Rods are clean only over the extended stroke length, and the grime ring sits at the seal.
- Track links and grousers are polished on the ground-facing surfaces as they cycle round.
- Mud accumulates where parts do not move relative to each other, and is scraped off where they do. For example, the tops of track shoes stay muddy, but the link rails where rollers run are shiny.
- In a game, mud and dust layers can be blended in dynamically with height and normal-based masks: dirt below a height threshold, dust on upward normals.

## Typical numbers

**Condition presets**

| Condition | Paint | Dirt | Metal | Rust | Decals |
|---|---|---|---|---|---|
| **New / showroom** | Full gloss, uniform colour | None | Teeth and edges painted or slightly shiny | None | Crisp |
| **Working (1-3 years)** | Satin, slightly faded top surfaces | Moderate dust, mud on lower 0.5-1 m and undercarriage | Teeth, edges and grousers polished | Light on tracks and fasteners | Slight fade |
| **Worn (5-10+ years)** | Noticeably faded and chalky, many chips, touch-up patches in a slightly different shade | Heavy, caked | Teeth worn short and blunt, edges rounded, links thin | Rust streaks, rust in chips | Faded, peeling, partly missing |
| **Derelict** | Heavily faded, peeling to primer, large rust areas | Old dried dirt, plant growth, bird mess, dead leaves | Everything rusted, no shine | Scaling, holes in thin sheet | Mostly gone |

- Dirt height band: mud up to about 30-50 % of the machine height on tracked machines in wet sites.
- Edge wear width: 2-10 mm along edges, with chip sizes of 2-30 mm.
- Bucket teeth wear: they lose 20-50 % of their length before replacement.

## Modelling checklist

- Pick a condition preset from the photos and apply it consistently to all parts.
- Generate masks: ambient occlusion (for crevice dirt), curvature (for edge wear), height (for mud band), and world-up normal (for dust).
- Assign bright polished metal to working surfaces: teeth, edges, grousers, sprocket flanks, rod surfaces.
- Add dark oil around fittings and grease blobs at pins.
- Add rust on unpainted steel, rust halos at the edges of polished areas, and rust streaks under bolts.
- Fade paint more on upward-facing surfaces. Dust the glass, with wiper arcs.
- Keep geometry clean. Use textures and materials for most weathering, and only add geometric damage (dents, bent guards, missing teeth) where the photos show it.

## Common mistakes in 3D models

- Uniform grime over the whole machine, including places dirt cannot reach.
- Shiny new paint with muddy tracks, or the reverse: inconsistent condition between parts.
- Polished edges on surfaces that never touch anything, and painted bucket teeth on a "working" machine.
- Rust on the paintwork of a new machine, or on chrome rods.
- Mud the wrong colour for the stated site.
- Glossy dirt that reads as plastic.
- Dirt that ignores gravity: streaks running sideways or upward.
