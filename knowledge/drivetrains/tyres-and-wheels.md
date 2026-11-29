---
title: Off-the-road tyres and wheels
tags: [drivetrain, tyres, wheels, rims, otr]
applies_to: [wheel-loader, haul-truck, articulated-dump-truck, grader, backhoe, telehandler, wheeled-excavator, skid-steer, scraper]
summary: Off-the-road tyre size notation, tread pattern codes, multi-piece rims and lock rings, solid and foam-filled tyres, and how tyres deform and look on working machines.
---

# Off-the-road tyres and wheels

## How it works

Off-the-road (OTR) tyres carry very heavy loads at low speed on rough, sharp ground.
- *Radial* tyres have steel belts under the tread. They flex at the sidewall, run cooler and give a flatter footprint.
- *Bias-ply* tyres have criss-crossed nylon plies. They have stiff, cut-resistant sidewalls and are cheaper.

**Size notation**

The usual pattern is *section width – construction – rim diameter*.
- `17.5R25`: 17.5 in nominal section width (about 445 mm), radial (`R`), for a 25 in rim. A typical mid wheel-loader size.
- `23.5R25`, `26.5R25`, `29.5R25`: progressively wider, on the same 25 in rim. Larger loaders and articulated trucks.
- `17.5-25`: the same size in bias construction (dash instead of R).
- `40.00R57`: the `.00` series has a nearly square profile, with a 40 in section on a 57 in rim. Rigid haul trucks of about 150-200 t.
- `59/80R63`: section width 59 in, aspect ratio 80 %, on a 63 in rim. Ultra-class trucks. Overall diameter is about 4 m.
- Metric forms such as `405/70R20` or `445/80R25` are common on backhoes, telehandlers and wheeled excavators.
- Agricultural or industrial sizes, such as `12-16.5` for skid steers.

Overall diameter is roughly rim diameter + 2 × section height, with section height ≈ width × aspect ratio. The aspect ratio is about 0.95-1.0 for the `.5` and `.00` series and 0.65-0.8 for low-profile tyres.

**Tread pattern codes**

These are the industry-standard codes. The letter gives the application and the number gives the depth and type.
- **E** = earthmover (haul trucks, articulated trucks, scrapers).
  - `E3`: rock, normal tread depth.
  - `E4`: rock, deep tread.
  - `E2`: traction.
- **L** = loader and dozer.
  - `L2`: traction, with open angled lugs.
  - `L3`: rock, with a normal tread and more closed blocks.
  - `L4`: rock deep tread.
  - `L5`: rock extra-deep tread, a very thick, almost solid tread for scrap, quarry face and underground work.
  - `L5S`: smooth (slick).
- **G** = grader. `G2` is traction.
- **C** = compactor (smooth). **IND** = industrial.

## What it looks like

- **Traction treads (L2/E2/G2).** Large chevron or angled bars with wide open voids, so they self-clean in mud. Often directional, with the chevron tips pointing forward on the top of the tyre for drive axles.
- **Rock treads (L3/E3/L4/E4).** Wide blocks separated by narrower grooves, with a solid centre rib or near-continuous central band. The shoulder blocks are thick.
- **L5.** Extremely thick, almost a smooth band with shallow grooves. Rounded edges. Looks massive.
- **Sidewall.** Raised moulded text and size markings. On a brand-free replica, keep the size code if you want, but remove brand names and tread-design names. There is a rim protector bead near the rim and a slight bulge where the tyre meets the ground.
- **Colour.** Black rubber, quickly greyed by dust. Tread voids hold mud and stones. The sidewall shows scuffs, cuts and faded patches.
- **Rims (wheels).**
  - *Small machines*: one-piece pressed-steel discs with stud holes, painted machine colour, white, grey or yellow.
  - *Mid and large machines*: **multi-piece rims**, 3-piece or 5-piece. A rim base, a fixed flange, a removable **side ring (flange)**, a **bead seat band** and a **lock ring** that snaps into a groove and holds it all together. Visually this shows as concentric rings on the outer face, with a narrow slot where the lock ring's split ends meet and a small notch for a pry bar.
  - The rim centre is a disc with 8-40+ stud holes and nuts, mounting to the planetary hub, or to wheel motor housings on haul trucks.
  - The valve stem is on the outer face, often with a protective guard.
  - Rear haul-truck tyres are mounted in **duals** (two per side) with a spacer.
- **Solid and foam-filled tyres.** Used on skid steers, scrap handlers and underground machines. Solid tyres have a press-on or bolt-on rubber band with round holes (apertures) through the sidewall. Very little or no bulge. Foam-filled tyres look like pneumatic tyres but never sag.

## How it moves and connects

- Wheels rotate about the hub axis, with angular speed equal to ground speed divided by the loaded rolling radius.
- **Deformation.** A loaded pneumatic radial tyre flattens at the contact patch. The loaded radius is about 92-96 % of the free radius. The sidewalls bulge outward slightly near the ground. Bias tyres flatten less but bulge more abruptly. A full loader bucket adds visible squat to the front tyres.
- The contact patch is roughly rectangular, about 0.3-0.4 × tyre width long on hard ground, and longer on soft ground.
- Steering wheels (rigid frames) rotate about kingpins. Articulated frames swing the whole axle.
- Tyre chains or protection chains (a mesh of steel links over the tread) appear on some loaders in quarries and scrap yards.

## Typical numbers

| Machine | Typical size | Overall diameter |
|---|---|---|
| Skid steer | 10-16.5 / 12-16.5 | 0.8-0.9 m |
| Backhoe rear | 16.9-28 / 19.5L-24 | 1.3-1.5 m |
| Telehandler | 405/70-24 | 1.2-1.3 m |
| Mid wheel loader (15-20 t) | 20.5R25 / 23.5R25 | 1.5-1.6 m |
| Large loader / ADT | 26.5R25-29.5R25 | 1.7-1.9 m |
| 100 t rigid truck | 27.00R49 | 2.7 m |
| 200 t truck | 40.00R57 | 3.6 m |
| Ultra-class truck | 59/80R63 | about 4.0 m |

- Tread depth: L3 about 40-55 mm on 25 in tyres. L5 about 80-110 mm. E4 on 57 in tyres about 90-110 mm.
- Inflation pressure: 3.5-7 bar.

## Modelling checklist

- Read the size from the photos or estimate from machine class. Compute the overall diameter and width before modelling.
- Choose the tread code (traction or rock) from what the photos show. Model the tread as real geometry for close views, normal-mapped for distance.
- Check tread direction on each axle.
- Model sidewall curvature, the rim-protector bead and a flattened contact patch with a slight bulge.
- Model the rim: one-piece disc, or multi-piece with lock ring and slot, studs and nuts, valve stem and guard.
- Duals on rear haul-truck axles.
- Weathering: dust on the sidewall, mud in the voids, scuffs.
- Remove brand and pattern names from the sidewall.

## Common mistakes in 3D models

- Car- or truck-like low-profile tyres on earthmovers. OTR tyres are tall and chunky.
- Perfectly round tyres touching the ground at a single point with no flattening.
- Traction chevrons pointing the wrong way, or rock treads on a muddy agricultural loader.
- Rims drawn as flat discs, with no lock ring, stud nuts or valve.
- Diameter derived from the photo's perspective without checking against the rim size, so the tyres are oversized or undersized.
- Single rear tyres on a rigid haul truck.
- Leaving brand logos and tread names moulded into the sidewalls.
