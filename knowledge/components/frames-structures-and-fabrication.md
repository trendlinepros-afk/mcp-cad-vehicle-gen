---
title: Frames, structures and fabrication
tags: [structure, fabrication, welding, boom, frame, castings, panels]
applies_to: [all]
summary: How booms, arms and frames are built from plate box sections and castings, typical plate thicknesses, welds, bosses, lugs, bolt patterns, panels, hinges and latches, and how real steel structures look.
---

# Frames, structures and fabrication

## How it works

Heavy-machine structures are mostly **fabrications**: steel plates cut by laser, plasma or flame, bent where needed and welded into **box sections**. A box resists bending and torsion efficiently.

- **Booms and arms (sticks).** Two side plates, a top flange and a bottom flange, with internal **diaphragms (bulkheads)** at intervals to stop the plates buckling. At highly loaded points (pin joints, cylinder mounts) designers insert **castings** or thick **forged bosses** welded into the box, because they spread load better and take a precise bore.
- **Main frames.**
  - *Loaders and articulated trucks*: two heavy longitudinal box rails joined by cross members.
  - *Excavator upper structures*: a thick centre deck plate with two vertical side beams (boom foot rails) running from the boom foot to the counterweight.
  - *Undercarriages*: a centre frame plus the track frames.
- **Steel grades.** Mild structural steel for panels and guards. High-strength low-alloy steel (yield 350-700 MPa) for structures. Wear-resistant plate (400-500 HB hardness) for buckets, liners and body floors.
- **Counterweights.** Cast iron or a steel shell filled with dense concrete or steel. Large, rounded castings.

## What it looks like

**Plate edges and corners**
- Visible plate edges are square or lightly chamfered. Machine-cut edges have fine vertical striations. Flame-cut thick plate is slightly rough.
- Bent plate shows inside radii of about 1.5-3 times its thickness.
- Box-section corners are welded, either sharp with a fillet weld or a bevelled full-penetration weld ground smooth. Modern booms are often formed from bent U-channels, giving rounded longitudinal corners.

**Weld seams**
- Raised beads of 6-15 mm, with a rippled texture.
- They run along every plate joint and around bosses and gussets.
- Robot welds are uniform. Manual welds vary slightly.
- Welds are painted over but still read as a slightly raised line with a soft shadow.
- Fillet welds sit in inside corners. Stitch welds are short intermittent beads on panels and guards.

**Bosses, lugs and pin joints**
- **Bosses**: thick rings or cylinders where pins pass. Their outer diameter is about 1.6-2.2 times the pin diameter. They protrude 10-40 mm beyond the plate.
- **Lugs (ears, clevises)**: paired plates with pins between them for cylinder ends.
- **Pin retention**: a bolt through the pin, a keeper plate with two bolts, or a nut on the pin end.
- **Grease fittings**: small nipples on the bosses.
- **Shims**: thin plates between the boss faces.

**Gussets, reinforcements and openings**
- **Gussets**: triangular plates, often with cut-off (snipped) corners where they meet welds.
- **Doubler plates**: extra plates welded over high-stress areas.
- **Lightening and access holes**: round or oval holes with rounded corners, sometimes with a raised rim. Large structures have inspection holes covered by bolted plates.

**Bolt patterns and castings**
- **Bolt patterns**: circular for slewing rings and motors. Rectangular for mounts. Hex heads with washers, 12-36 mm, evenly spaced (about 3-5 × bolt diameter).
- **Castings**: smoothly blended shapes, generous fillets of 10-50 mm, slight draft, cast surface texture, and often parting lines. Typical castings are boom-foot ends, axle housings, counterweights and bucket linkage nodes.

**Panels, doors, hinges and latches**
- **Panels and doors**: 1.5-3 mm sheet steel, aluminium or composite. They have stiffening swages (pressed ribs), folded edges or hems, and an even 3-8 mm gap around each one with a rubber seal.
- **Hinges**: exposed piano hinges, or 2-3 barrel hinges, or hidden gooseneck hinges.
- **Latches**: a recessed pull handle or a lockable T-handle or key barrel. Gas struts hold doors open.
- **Paint**: a smooth, semi-gloss to satin finish over everything, with structures in the machine's main colour and undercarriages, counterweights or lower frames often in black or dark grey.

## How it moves and connects

- Structures rotate about pins. The boom pivots on the frame, the arm on the boom, and the bucket on the arm through a linkage.
- Cylinders attach to lugs. The cylinder eye has a spherical bearing that rotates on the pin.
- Pin axes must be parallel within an assembly (all excavator front pins are parallel to each other and horizontal), and the lugs must have clearance so the arm can swing through its range without clashing.
- Hood panels and doors hinge open. Counterweights are bolted and removable for transport.
- Bolted joints (slewing ring, counterweight, cab) form flat machined faces. Often there is a visible ring of bolt heads.

## Typical numbers

| Element | Compact (1-8 t) | Mid (15-30 t) | Large (40-100 t) | Mining (200 t+) |
|---|---|---|---|---|
| Boom side plates | 6-10 mm | 10-16 mm | 16-25 mm | 25-50 mm |
| Boom top/bottom flanges | 8-12 mm | 12-25 mm | 20-40 mm | 40-80 mm |
| Main frame rails | 10-16 mm | 16-30 mm | 25-50 mm | 50-100 mm |
| Main pin diameter | 35-60 mm | 80-110 mm | 110-160 mm | 180-300 mm |
| Panel sheet | 1.5-2.5 mm | 2-3 mm | 2-4 mm | 3-6 mm |

- Excavator boom depth: about 1/6 to 1/8 of its length at the deepest point, tapering at both ends.
- Fillet weld leg length: typically about 0.7 × the thinner plate thickness.
- Typical boss protrusion: 10-40 mm.

## Modelling checklist

- Build booms and frames as box sections with real wall thickness wherever an edge or opening is visible.
- Add bosses at every pin location, with pins, keeper plates and bolts, and grease fittings.
- Add weld beads (or bevel-plus-normal-map) along plate joints and around bosses.
- Use chamfers or small bevels (1-3 mm) on cut edges so they catch light. Use larger fillets on castings.
- Add gussets, doubler plates, diaphragm hints (rows of welds or plug welds), and access covers with bolt rings.
- Model panels with a gap, hinges, latches and swages. Separate the parts that open.
- Check that pin axes are parallel and that moving parts have clearance through their full range.

## Common mistakes in 3D models

- Booms as single extruded shapes with perfectly sharp edges and no welds or bosses.
- Pins sitting flush with the plate, or drawn as plain cylinders with no retention.
- Cast-looking smooth blobs where the real part is a crisp plate fabrication, or the reverse.
- Plate thickness inconsistent with scale (paper-thin boom plates visible at holes).
- Doors and panels that are solid with the body, with no seams.
- Over-bevelled edges that make steel look like moulded plastic.
- Hinge lines on the wrong side relative to how the door actually opens.
