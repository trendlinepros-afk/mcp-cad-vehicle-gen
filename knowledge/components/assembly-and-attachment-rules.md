---
title: Assembly and attachment rules (hard build rules)
tags: [rules, clipping, attachment, brackets, pins, welds, bolts, joints, end stops, contacts, assembly]
applies_to: [all]
summary: The two hard rules every model must pass (no clipping at rest or anywhere in its motion; every piece attached the way the real part is fastened), how real machines are fastened, and how to declare the real-life overlaps the rules allow.
---

# Assembly and attachment rules

Vehicle Studio checks every model against two **hard build rules** on every save, bake and export.
A model that breaks either is refused. Build it right the first time by assembling it the way the
real machine is assembled.

## Rule 1: no clipping

No part may pass through another part, **at rest or anywhere in its range of motion**. Every joint
is checked at both of its limits.

Allowed overlaps (and only these):

- **A child on a joint and its parent, around the joint's pin.** A hinge pin passes through both
  parts. Overlap far from the pin is still clipping.
- **A child on a fixed joint and its parent.** It is welded or bolted on.
- **Declared contacts**, for real-life overlaps between parts that are not parent and child:
  - `pin`: a pin, shaft or bearing through both parts at a point, within a radius. Examples: a
    cylinder eye in its lugs, a sprocket on its final-drive hub, an upper on its swing bearing, a
    joystick gimbal in its console.
  - `slides`: one part telescopes inside the other, such as a piston rod in its barrel or a
    telescopic boom section.
  - `meshes`: parts that interlock or roll on each other, such as track links, rollers on a chain,
    or gears.

**Joint travel stops before parts meet.** On a real machine, cylinder stroke and end stops limit
every joint before metal reaches metal. The builders search each joint's range and stop it just
short of contact. If a joint can barely move, the geometry is wrong. Fix the parts, not the limit.

Common causes of clipping and the real-life fix:

| Problem | Real-life fix |
|---|---|
| Cylinder barrel passes through its mounting lugs | Space the lugs wider than the barrel (about 1.1 × barrel radius from the centre line); the pin is long enough to pass through both lugs |
| Piston rod pokes out through the barrel's base when retracted | The rod is shorter than the barrel's free length at full retraction |
| Lines or hoses run through brackets or lugs | Route them beside the brackets, or along the side plates, with clamps |
| Frame runs into a wheel | The frame stops short of the wheel; a fork, yoke or bracket carries the wheel's axle |
| Upper or counterweight dips into the tracks | The tail stays above the track top at every swing angle |
| Pedal or lever presses into the floor | Stop its travel before it reaches the floor |

## Rule 2: everything attaches

Every solid piece must touch the machine, directly or through other pieces, the way the real part is
fastened. Nothing floats, not even by a few millimetres.

How real parts are fastened:

- **Lights:** on a bracket or stem down to the roof, boom or body, with a base plate.
- **Mirrors:** clamped to a pillar or handrail post by a collar, on an arm that reaches it.
- **Glass:** seated in a rubber seal groove, so the pane's edges run into the pillars, rails, sill and panels.
- **Steps and ladders:** on brackets welded to the body, or on stringers that reach the deck.
- **Handrails:** posts welded into the deck (they start inside it), with stand-off brackets where they run beside a wall.
- **Doors, lids and hoods:** on hinge pins and knuckles that reach the frame.
- **Wheels, rollers and idlers:** on axles carried by forks, yokes or brackets on the frame.
- **Consoles and seats:** bolted to the floor plate or the seat suspension, never hovering.
- **Interior trim and headliner:** fixed to the shell or the roof's underside.
- **Small hardware (buttons, switches, caps):** seated in the surface they sit on.
- **Hoses:** end at fittings on the parts they connect.

Rounded edges remove material. A part placed exactly on an edge can end up a few millimetres clear
of it after rounding, so seat parts slightly into what they mount on (a weld fillet, a seal groove,
a spigot).

## Workflow

1. Build parts in their real places, with their real fastenings (brackets, pins, welds).
2. Give every moving part a joint, and declare its real contacts.
3. Save. The rules run automatically. If anything is refused, fix every listed violation the real way and save again.
4. `check_rules` shows where any model stands.
