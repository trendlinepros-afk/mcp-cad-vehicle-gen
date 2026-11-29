---
title: Machine linkages
tags: [kinematics, linkage, four_bar, boom, bucket, z_bar, articulation, blade, moldboard, hoist]
applies_to: [excavator, dozer, wheel_loader, backhoe_loader, motor_grader, scraper, haul_truck]
summary: The main implement and frame linkages of heavy machines, which joints are driven and which are passive, and how to solve their closed loops in a model.
---

# Machine linkages

## How it works

A linkage is made of rigid links joined by pins (see joints-and-pins.md). A **driven** joint is one whose motion is set directly, usually by a cylinder changing length. **Passive** joints follow. In a **closed kinematic loop** the links form a ring, so the passive angles must be *solved* from the driven input. They cannot be animated on their own.

- A **cylinder** is a variable-length link between two pins. Setting its length turns the joint it spans.
- A **four-bar** has four links in a loop with one input. Given the input angle (or cylinder length), the positions of the other two moving links follow from intersecting two circles.
- Solve each unknown pin as the intersection of two circles around known pins, keeping the same branch every frame.

### Excavator: boom, stick (arm), bucket

An open chain of three revolute joints on the upper frame: boom foot, boom-stick pin, stick-bucket pin. Each joint is driven by its own cylinder:
- **Boom**: 1-2 cylinders from the upper frame (below and in front of the boom foot) to a boss on the underside or sides of the boom. Each cylinder plus the frame and boom makes a triangle.
- **Stick**: one cylinder from the top of the boom to the top of the stick, behind the boom-stick pin. Extending it pulls the stick in, toward the cab.
- **Bucket**: a cylinder on top of the stick drives a **four-bar**. The links are the stick (ground link), the **side links ("dogbones")** pinned to the stick near its tip, the **H-link (power link, guide link)** pinned to the bucket's rear lug, and the bucket itself pinned to the stick tip. The bucket cylinder rod, the side links and the H-link all meet on one common pin.
- *Why the four-bar*: a cylinder pushing the bucket directly would give only about 90-100° of rotation. The four-bar stretches it to about 160-180° and keeps breakout force high through the curl.
- Driven: 3 cylinders. Passive: side link and H-link. Solve the common pin from cylinder length and side-link length, then the bucket's H-link pin from H-link length and the bucket pivot.

### Wheel loader: Z-bar and parallel linkages

Two lift arms are pinned to the front frame's **loader tower** and to the bucket's lower hinge points. Two lift cylinders (frame to arm) raise them.
- **Z-bar (Z-kinematics)**: a single large tilt cylinder on the frame pushes the top of a **bellcrank** pivoted on a cross tube between the arms. The lower end of the bellcrank pulls a short **tilt link** to the upper bucket lug. Seen from the side, the cylinder, bellcrank and link make a Z. It gives strong breakout (the cylinder extends to rack back, using the large cap-end area) and quick dump. 
- **Parallel / XR / tool-carrier linkage**: tilt cylinders (often two, or one with a parallel bar) and links arranged as a near-parallelogram, so the bucket or fork stays level through the lift. Common on tool carriers and machines with long reach.
- Driven: lift cylinders and tilt cylinder(s). Passive: bellcrank, tilt link and bucket angle relative to the arm.

### Backhoe loader

The front is a loader linkage (usually parallel, with self-levelling). The rear backhoe is a small excavator arm on a **swing post** (vertical pin, 1-2 swing cylinders): boom, dipper and bucket four-bar, with an optional telescopic dipper. Two **stabiliser legs** pivot down at the rear corners.

### Dozer

- **Push arms / C-frame**: two long arms (or a C-shaped frame) pivoted on trunnions on the track frames, reaching forward to the blade. Blade **lift cylinders** are mounted on the main frame or on top of the radiator guard near the front and pull or push the blade up and down. The blade moves on an arc about the trunnion pins.
- **Tilt**: a tilt cylinder (or brace) between one push arm and the top corner of the blade rolls the blade about a fore-aft axis, lifting one end. **Pitch**: changing the length of the brace pair tips the cutting edge forward or back. Six-way blades add two angle cylinders on a C-frame.
- **Ripper**: a **parallelogram** linkage at the rear (top link, lower link, frame mount, carrier beam) driven by lift cylinders keeps the shank at a constant angle as it lowers. Some add a pitch cylinder in the top link.

### Motor grader

- **Drawbar**: an A- or Y-shaped frame pinned by a ball joint at the very front of the main frame. It carries the **circle**, a large toothed ring turned by a hydraulic motor and worm gear, which carries the **moldboard** (the curved blade) on side rails.
- Two **lift cylinders** hang the back of the drawbar from a saddle on the main frame. Moving them together raises the blade; moving them separately tilts it. A **sideshift cylinder** slides the drawbar sideways. Circle rotation turns the blade. The moldboard slides along its rails (blade sideshift) and pitches forward or back.
- **Front wheel lean**: the front axle has leaning kingpins, with wheels tilted up to about ±15-20° by a lean cylinder and tie bar, to resist side draft.
- **Articulation**: a vertical hinge ahead of the cab, ±20-25°, driven by two cylinders. The rear wheels ride on oscillating **tandem bogies**, two per side.

### Frame articulation and oscillation (loaders, articulated haulers)

- **Articulation joint**: upper and lower vertical pins at the frame break point. Two steering cylinders, one on each side, connect front and rear frames. Steering range is about ±35-45° on loaders. Front and rear wheels track the same path.
- **Oscillation**: on loaders, the **rear axle** is mounted on a fore-aft trunnion, ±10-15°, so all four wheels touch uneven ground. On articulated haulers, a **rotating ring or tube** behind the hitch lets the front and rear frames roll relative to each other, up to about ±15-45°.

### Dump body hoist

The body pivots on a pair of **rear hinge pins** near the back of the chassis. Hoist cylinders (single-stage on haul trucks, often two-stage or telescopic on articulated and road trucks) run from the chassis to the body underside, ahead of the hinge. Raise angle is roughly 45-60°. The cylinder's angle and length change as the body rises. The cylinder is a two-force member and must line up with its pins at every angle, in a triangle with the hinge.

## What it looks like

- Links are welded box sections or thick plates with large bosses at each end.
- Excavator side links: a pair of flat plates, slightly curved, on either side of the stick. H-link: a heavy H-shaped or box link.
- Loader bellcrank: a large steel lever, often a box or double plate, on the cross tube at mid-arm height.
- Dozer push arms: long box beams, painted, running along the outside of the tracks.
- Grader circle: a toothed ring about 1.5 m across under the main frame, carrying the moldboard below.

## How it moves and connects

Build the hierarchy along the open chain (frame, boom, stick, bucket), then add closed-loop links as solved helpers: cylinders aim from base pin to rod pin, and four-bar links are placed by circle intersection each frame. Check that every cylinder stays between L_min and L_max (see cylinders.md).

## Typical numbers (approximate)

| Item | Range |
|---|---|
| Excavator bucket rotation | 160-180° |
| Loader rack-back at ground | 40-50° |
| Loader dump angle at full height | 45-50° |
| Dozer blade tilt | ±0.5-1 m at the corner (±5-10°) |
| Dozer blade pitch | ±5-10° |
| Grader circle rotation | 360° |
| Grader articulation | ±20-25° |
| Loader articulation | ±35-45° |
| Dump body raise | 45-60° |

## Modelling checklist

- Every link present: side links, H-link, bellcrank, tilt link, push arms, braces.
- Each closed loop solved, not animated independently.
- Cylinders between pin centres, within their stroke limits, at every pose.
- Driven joints identified; passive joints computed.
- Articulation and oscillation pivots on the real axes (vertical pins at the frame break; fore-aft trunnion for the axle).

## Common mistakes in 3D models

- Rotating the bucket directly about its pin while the H-link and side links stay frozen.
- Leaving out the side links or H-link entirely.
- Loader bucket and arms on one pivot instead of separate lift and tilt chains.
- Dozer blade lifting about the track centre instead of the push-arm trunnions.
- Grader blade attached directly to the frame without drawbar or circle.
- Articulated machines steering with the front wheels instead of bending at the frame.
- Linkages that "flip" to the other solution branch partway through an animation.
