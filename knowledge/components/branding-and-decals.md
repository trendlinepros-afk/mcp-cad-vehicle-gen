---
title: Branding and decals
tags: [branding, decals, trademarks, paint, texturing, legal]
applies_to: [all]
summary: What to remove from a reference machine to make a brand-free replica, what generic paint and safety colouring can stay, and how to restore surfaces cleanly after removal.
---

# Branding and decals

## How it works

Vehicle Studio builds **generic, brand-free replicas**. Reference photos show real machines covered in identifying marks.

A manufacturer's identity is carried by more than its logo. It is also in model numbers, characteristic colour schemes and stripes, distinctive graphic shapes, moulded badges and sometimes unique styling features.

The aim is a model that looks like a believable machine of that type and class, but that no viewer could reasonably take for, or attribute to, a specific brand or product. Be careful: anything that could signal endorsement or origin should go.

## What it looks like

**Must be removed**
- **Logos and wordmarks**, wherever they appear: on the boom, the counterweight, the hood sides, the cab glass, the seat, the steering wheel hub, the display boot screen, cast lettering on the valve cover or counterweight, wheel hubs, tyre sidewalls, and the grilles.
- **Model numbers and series names**: large numerals on the boom, counterweight or hood. Small badges on the cab.
- **Product-line or technology badges**: names for hybrid systems, engines, hydraulic systems or emissions packages.
- **Dealer, rental and owner markings**: company names, phone numbers, fleet numbers that identify a real business, plant ID plates and QR codes.
- **Brand colour stripes and graphics**: swooshes, coloured bands, two-tone splits or accent panels that are characteristic of a particular maker. Also a maker's signature colour combination when used together with other identifying shapes.
- **Embossed or moulded marks**: logos pressed into tread patterns, rubber pads, step treads, mirror housings, lights and plastic parts.
- **Licence plates and registration numbers.**
- **Safety decal text**: the wording of warning labels, which may be copyrighted and is often branded. Also any maker-specific instruction labels and diagrams.
- **Serial and identification plates**: the riveted metal data plate.

**Can stay**
- **Plain paint**: a single body colour or simple two-colour scheme (body plus black undercarriage or counterweight). Common industry colours such as yellow, orange, white, grey, green or red are fine as plain colours. If a colour is strongly associated with one brand, combine it with a generic layout and no brand graphics, and consider a slightly different shade.
- **Generic safety colouring**: high-visibility yellow handrails, red emergency stop on a yellow background, red and white or yellow and black diagonal reflective stripes, amber beacons, red rear and amber side reflectors.
- **Generic shapes of pictogram-free warning panels**: plain yellow or orange rectangles in the positions where labels sit, if needed for realism, with no text. Or generic, self-designed pictograms that follow common convention (a hand-crush triangle, a lifting hook), with no copied artwork.
- **Functional markings**: blue DEF filler cap, fluid colour-coded caps, lift-point and tie-down symbols that are generic, grease point markers.
- **Tyre size codes** (they are an industry standard, not a brand).
- **Invented, clearly fictional names or numbers** only if the user explicitly asks for them.

## How it moves and connects

This is a texturing and geometry clean-up pass that happens after modelling:

1. **Inventory.** Go through every reference photo and list each identifying mark and its location: decals, badges, moulded marks and colour graphics.
2. **Decide.** For each, decide: remove, replace with plain paint, or replace with a generic equivalent.
3. **Restore the surface.**
   - *Decals*: fill with the surrounding base paint. Continue weathering across the area so no clean "ghost" rectangle remains. Also no darker outline: on real machines, a removed decal can leave a less-faded patch, so match the surrounding fade unless a ghost is deliberately wanted (it should still be unreadable).
   - *Stripes and graphics*: repaint in the base colour, or in a neutral second colour with a new, simple boundary (such as a straight horizontal split) that does not echo the original shape.
   - *Embossed or cast lettering*: flatten the geometry and replace it with a plain surface, generic ribbing or a smooth panel.
   - *Glass and screens*: clear glass, a blank or generic display UI.
   - *Tyres*: remove the brand and pattern name rings. Keep only generic sidewall ribs and optionally the size.
4. **Check silhouette features.** If a unique, recognisable styling element (an unusual grille shape or a signature cab outline) would identify the maker by itself, soften it toward the generic form for that machine class, while staying true to the function and proportions.

## Typical numbers

- A mid excavator typically carries 2-6 brand or model marks (boom sides, counterweight, cab), 20-60 safety and instruction labels, and 1-3 dealer markings.
- Boom model numbers are often 200-600 mm tall. Counterweight logos are 300-1,000 mm wide.
- Safety labels are typically 50-200 mm wide.
- Reflective stripe tape is about 50-100 mm wide, in diagonal bands at 45°.

## Modelling checklist

- Inventory all identifying marks from every view, including the rear, the top, the interior and the tyres.
- Remove all logos, wordmarks, model numbers, technology badges, dealer and owner markings, plates and safety-label text.
- Replace brand-specific stripes or colour splits with plain or simple generic schemes.
- Flatten cast or moulded lettering in the geometry.
- Rebuild weathering across cleaned areas so the patches are invisible.
- Keep generic safety colours, reflectors and functional markings.
- Do a final pass: zoom out and ask whether anyone could name the brand. If yes, find out why and fix it.

## Common mistakes in 3D models

- Removing the logo but leaving the model number, or the distinctive stripe.
- Clean rectangles where decals used to be, which reveal exactly where a brand mark was.
- Forgetting small or hidden marks: tyre sidewalls, the seat, the steering wheel, cast lettering, lights, the windscreen sticker, the counterweight rear.
- Inventing a fake brand that mimics the original's font or shape.
- Removing generic safety colouring as well, which makes the machine look unrealistic.
- Copying real warning-label artwork and text instead of using blanks or original pictograms.
