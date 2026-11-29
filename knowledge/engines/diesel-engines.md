---
title: Diesel engines
tags: [engine, diesel, powertrain]
applies_to: [all]
summary: How off-road diesel engines work, what the block, head, turbo and ancillaries look like, and how they are mounted and enclosed on heavy machines.
---

# Diesel engines

## How it works

Almost every conventional heavy machine is powered by a four-stroke, compression-ignition diesel engine.

- **Four-stroke cycle.** *Intake*: the piston moves down and draws air in, with no fuel yet. *Compression*: the piston rises and squeezes the air at roughly 15:1 to 19:1, which heats it to 500-700 °C. *Power*: fuel is injected at very high pressure, ignites by itself in the hot air, and the expanding gas drives the piston down. *Exhaust*: the piston rises again and pushes the burnt gas out through the exhaust valves. Each cylinder fires once every two crankshaft turns.
- **Turbocharger.** Exhaust gas spins a turbine wheel. The turbine is on the same shaft as a compressor wheel, which forces extra air into the engine. Nearly all machines over about 50 kW are turbocharged. Some large engines use two turbos, either in series or one per bank.
- **Charge-air cooler (CAC, aftercooler, intercooler).** Compressing the air heats it to 150-200 °C. Before it reaches the intake manifold it passes through an air-to-air cooler that sits in the cooling package, so the denser, cooler air makes more power and less NOx.
- **Common-rail injection.** A high-pressure pump fills a thick steel "rail" (an accumulator tube) at 1,600-2,500 bar. Electronically controlled injectors, one per cylinder, take fuel from the rail and spray it in several precisely timed pulses. Older engines used a mechanical in-line or rotary pump with separate pipes to each injector.
- **Governing.** Machine engines usually run at a fixed or near-fixed speed, typically 1,800-2,200 rpm at rated power. The hydraulics or transmission vary the work done, not the operator's foot.

## What it looks like

- **Layout.** *Inline* engines (3, 4 or 6 cylinders in a row) dominate up to about 15-18 litres. They are long and narrow and suit a machine's long engine bay. *V-engines* (V8, V12, V16, V20) power large haul trucks, big dozers and large excavators. They are short and wide, with the turbos and exhaust often mounted in the "V" or at the rear.
- **Block.** A grey cast-iron (sometimes compacted-graphite) casting with ribbed sides, freeze/core plugs, a bolted-on oil cooler housing, and the starter motor and alternator on brackets. The finished engine is usually painted one colour: grey, black, beige, yellow or the maker's own colour, often lightly sprayed over hoses and wiring as well.
- **Cylinder head(s).** A slab on top of the block. Inline engines use either one long head or one head per cylinder. The **valve cover (rocker cover)** sits on top: a pressed or cast lid, often with a moulded logo area (replace with a plain surface), a breather tube and injector harness grommets.
- **Intake side.** An intake manifold runs along one side, and a large-bore pipe or rubber hump hose comes in from the charge-air cooler.
- **Exhaust side.** A cast-iron exhaust manifold, rust-brown or dull grey, often covered by a quilted or perforated heat shield, feeds the turbo. The turbo is a snail-shaped pair of housings (hot side dark iron, cold side cast aluminium) with V-band clamps. It usually sits high on the exhaust side, towards the rear.
- **Oil pan (sump).** A pressed-steel or cast tray under the block. It is deeper at one end and has a drain plug. Front-sump or rear-sump designs are chosen to clear the machine's frame or axle.
- **Front of engine.** The crank pulley and vibration damper (a thick disc), poly-V or V-belts, an automatic tensioner, the water pump, and a fan drive or fan hub.
- **Rear of engine.** A bell-shaped **flywheel housing** (cast iron or aluminium, with a circular bolt flange). A torque converter, a pump drive gearbox or a generator bolts to it.
- **Ancillaries.** Spin-on fuel and oil filters (white, blue, black or yellow canisters about 90-120 mm across), a water separator bowl, the ECU (a finned aluminium box), wiring looms in black corrugated conduit, the dipstick tube and the oil filler cap.

## How it moves and connects

- **Mounting.** The engine sits on 3 or 4 rubber isolation mounts (cylindrical or wedge-shaped rubber blocks in steel cups) bolted to the main frame or the upper structure.
- **Power path.** The flywheel feeds one of three things: a pump drive gearbox with 2-4 hydraulic pumps bolted around it (excavators, compact loaders), a torque converter and powershift transmission (loaders, dozers, trucks), or a generator (diesel-electric machines).
- **Enclosure.** The engine is almost always hidden under a **hood/engine cover**: a sheet-steel or composite enclosure with hinged side doors (gas-strut assisted) or a one-piece tilting hood. On excavators it sits transversely at the rear of the upper structure, behind the cab, with the counterweight behind it. On wheel loaders and dozers it is longitudinal, ahead of the operator on dozers and behind the cab on loaders. On haul trucks it is under the front deck, with the radiator at the very front.
- **Visible clues.** You rarely see the engine block itself. What shows is the hood shape, side grilles, the exhaust stack and the air pre-cleaner poking through the hood, and service doors. Vibration is small: at idle the hood and stack shake a few millimetres.

## Typical numbers

| Machine class | Displacement | Cylinders | Rated power |
|---|---|---|---|
| Mini excavator / compact loader (1-6 t) | 1.0-3.4 L | 3-4 inline | 10-55 kW |
| Mid excavator / backhoe (8-25 t) | 3.4-7 L | 4-6 inline | 55-130 kW |
| Large excavator / wheel loader (30-50 t) | 7-13 L | 6 inline | 180-300 kW |
| Mining dozer / large loader | 15-32 L | 6 inline or V12 | 300-650 kW |
| Ultra-class haul truck / mining shovel | 50-120 L | V12-V20 | 1,500-3,000+ kW |

- Physical size of a 6-cylinder inline 7 L engine: about 1.1 m long × 0.75 m wide × 1.0 m high, 550-700 kg dry.
- 6-cylinder 13 L: about 1.4 × 0.9 × 1.2 m, roughly 1,100-1,300 kg.
- Large V16 mining engine: about 3 × 1.6 × 2 m, 8-10 t.
- Bore × stroke typically runs from 90 × 110 mm (small) to 170 × 190 mm (mining).

## Modelling checklist

- Decide inline or V from machine size, then size the block from the table.
- Model the engine only to the level that is visible. On most machines that means the hood, grilles and openings, plus anything seen through open doors in the reference photos.
- If the engine is exposed (open-frame machines, removed panels, cutaway views): block, head, valve cover, sump, flywheel housing, turbo with heat shield, intake hump hose, filters, belts and pulleys, starter, alternator.
- Put the turbo on the exhaust side, linked to the stack position. The stack exits above the turbo or aftertreatment, not at random.
- Add the rubber mounts and frame brackets. Do not let the engine float.
- Use one paint colour for the block and head, bare or darkened metal for the exhaust manifold, aluminium for the compressor housing, black rubber for the hoses.
- Add a hood with hinge lines, door seams, gas struts (if open) and latch recesses.

## Common mistakes in 3D models

- Exhaust stack position unrelated to where the turbo and aftertreatment actually are.
- Engine so oversized that it would not fit under the hood, or so small that it leaves an empty bay visible through the grilles.
- V-engine used on small or mid machines (almost always inline), or an inline engine on an ultra-class truck.
- Shiny chrome engine parts. Real engines are painted, matte, and dusty.
- No flywheel housing or pump drive, so the engine simply ends.
- Valve covers with manufacturer logos or cast lettering left in place.
- Hood panels with no seams, hinges or latches, which makes them read as a solid block.
