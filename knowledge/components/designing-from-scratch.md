---
title: Designing a machine from scratch (part by part)
tags: [workflow, modelling, from scratch, parts, shapes, tracks, cylinders, detail, realism]
applies_to: [all]
summary: Every model is designed from scratch from the reference photos and spec, part by part: no templates or stock machines. How to lay out a machine, which shapes suit which real parts, crawler tracks and hydraulic cylinders as components, and how to reach photo-level detail.
---

# Designing a machine from scratch

Vehicle Studio has **no templates and no stock models** for any machine type, excavators
included. Every model is designed from scratch for the machine in the photos, part by part. Take
dimensions from the spec (or from the photos and typical proportions), and look and detail from
the photos.

## Workflow

1. **Study the photos.** Work out the main assemblies and how they connect: base, frame, body,
   cab, arms, wheels or tracks, attachments. Note what moves and about which axis.
2. **Lay out the major masses** with `set_custom_machine`, at their real sizes and positions.
   The first part is the base (the undercarriage or frame); everything else hangs off it.
3. **Render and compare** (`render_view`, `compare_photo`) at the photos' angles. Fix the
   proportions before adding detail.
4. **Build each assembly properly** with `edit_custom_machine`, one assembly per call. Replace
   the rough masses with the real parts: plates, gussets, lugs, bosses, pins, seams, hoses,
   lights, glass, steps, handrails and the interior.
5. **Check again** after each assembly. The hard rules run on every save. Fix what they report
   the way the real machine is built.
6. **Then texture** (get_texture, set_texture, bake_textures).

## Which shape for which real part

| Real part | Shape |
|---|---|
| Panels, hoods, doors, counterweights, roofs, cushions | `rounded_box` (radius on every edge; `crown` for domed tops, `bulge` for bowed sides) |
| Bucket wrappers, fenders, hoods, curved panels, chutes | `plate`: a bent plate following the real curve |
| Booms, sticks, side plates, brackets, gussets, ears, lugs | `extrude` of the true side outline with `smooth: true` and an `edge_radius`; pin bores as `holes` |
| Anything that tapers or flares along its length (booms, bucket sides, tanks, cab shells) | `loft` through outlines at stations along it |
| Pins, shafts, bushings | `cylinder` |
| Wheels, tyres, rims, hubs, rollers, idlers, lenses, knobs, tanks, exhaust tips | `lathe` of the real cross-section (radius, height) |
| Bent pipes, hoses, handrails, wiring, seat piping | `sweep` along the real path |
| Straight tubes and rods | `tube` |
| Joystick boots, gaiters, dust covers | `bellows` |

A real part is many shapes: put them in one part's `shapes` (a bracket's plate, gussets and boss;
a work light's housing, bezel, lens and mount). Use `material` per shape for chrome, rubber, glass
and paint within one part.

**Match the photos' curves exactly.** If it is curved in the photos, it must be curved in the model.
Trace the curve with a few control points and `smooth: true`; the shape follows a smooth curve
through them. Give a point twice where the real part has a sharp corner. For example, a bucket is
a `plate` wrapper bent round its real side profile, between two smooth `extrude` side plates whose
outline follows the wrapper and the mouth's curve, with `extrude` ears (pin bores as `holes`) on
top, a lip bar, and teeth on adapters along the cutting edge.

**Nothing may look blocky.** Give every visible edge a fillet or a rounded edge, use the real
outlines (not boxes), and add the details the photos show.

## Components

- **Crawler tracks** (`tracks`): give the rear (sprocket) and front (idler) centres and pitch
  radii, the side position `y`, the shoe width and the pitch. The chain of shoes runs round them
  with a travel input named after the track. Model the sprocket, idler, track rollers and carrier
  rollers yourself as parts with `spins_with` that track, and the track frame between them.
- **Hydraulic cylinders** (`cylinders`): give the barrel's part and pin point, and the rod's part
  and pin point. The barrel and rod stay on both pins as the hinges between them move. Those
  hinges must turn about Y (booms, sticks, buckets, loader arms, dump bodies). Model the lugs
  each pin passes through, spaced wider than the barrel.

## Moving parts

Give every part that moves on the real machine its `hinge`, for example a slewing upper about Z, a
boom about Y, or a door about its hinge line. Put the part's `position` on its pivot. Hinge ranges
are stopped automatically where parts would meet, as real end stops do. If a joint can barely
move, the geometry is wrong.

## Into the game (Dirt Digger)

The game needs more than the model: masses, controls, the seat, lamps and hydraulics. They live in the project's game
block:

1. `get_game_spec` gives a draft worked out from the model and the researched spec. Every guess is listed in
   `estimated`.
2. Check each value against the real machine, then save the block with `set_game_spec`.
3. Run `check_game_pack` until it passes with no warnings. It reports each cylinder's bore, rod, closed length and
   stroke, with any problem in millimetres.
4. Run `export_pack`.

Things that make an export work in the game:

- **Build the machine standing on the ground** (z = 0) with its middle at x = y = 0. That point is the model's
  origin in the game.
- **Group parts into bodies.** Each hinged part becomes a body. Parts that don't move join the body they hang on.
  The game takes 24 bodies at most, counting wheels and each cylinder's barrel and rod, so don't make fixed parts
  hinged.
- **Give every cylinder a lever** (`boom`, `stick`, `bucket`, `blade`, `tip`, `steer`, `aux1`...), and its real bore
  and rod.
- **Turn a full-swing upper with a motor** in the game block's `motors`, not with a cylinder.
- **Mark the wheels.** On a wheeled machine, list each wheel's part in `wheels`. It becomes the drawn wheel.
- **Use plain names.** Material and part names must not contain a maker's name or a model number.
