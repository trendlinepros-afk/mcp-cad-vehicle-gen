//! Typical sizes and numbers by machine class, and the order to build a
//! machine in, so an AI needn't guess or do paid research. Ranges are
//! what such machines commonly have across makers; nothing here is one
//! maker's data.

struct Guide {
    keys: &'static [&'static str],
    title: &'static str,
    sizes: &'static str,
    numbers: &'static str,
    look: &'static str,
    stages: &'static str,
}

const GUIDES: &[Guide] = &[
    Guide {
        keys: &["mini excavator", "mini digger", "compact excavator", "mini ex"],
        title: "Mini excavator (1 to 6 t)",
        sizes: "By operating weight W in tonnes (interpolate):\n\
| W | length, arm folded | width | height | track length on ground | track width (belt) | tail radius | dig depth | bucket width |\n\
|---|---|---|---|---|---|---|---|---|\n\
| 1.5 | 3.6 m | 0.99 m | 2.3 m | 1.2 m | 0.23 m | 0.65 m | 2.3 m | 0.40 m |\n\
| 2.5 | 4.3 m | 1.45 m | 2.4 m | 1.5 m | 0.25 m | 0.78 m | 2.7 m | 0.45 m |\n\
| 3.5 | 4.8 m | 1.55 m | 2.45 m | 1.65 m | 0.30 m | 0.80 m (zero tail) to 1.3 m | 3.1 m | 0.50 m |\n\
| 5.5 | 5.5 m | 1.95 m | 2.55 m | 2.0 m | 0.40 m | 1.0 to 1.6 m | 3.8 m | 0.60 m |\n\
Proportions: house about as wide as the tracks and round at the back; boom foot on a swing bracket at the front of the house (the boom swings left and right about a vertical pin, about 70 deg one way and 50 the other); boom 0.52 x length, stick 0.30 x length; a dozer blade the tracks' width, 0.3 to 0.4 m high, on two arms in front; rubber belts; canopy with four posts or a closed cab, roof at the height above; ground clearance 0.28 to 0.33 m; sprocket at the rear, idler in front, 3 to 5 bottom rollers a side.",
        numbers: "Engine 10 to 35 kW (3.5 t: 18 to 22 kW diesel, 3 cylinders). Hydraulics 20 to 25 MPa, 2 x 30 to 45 L/min plus a gear pump. Travel 2.5 / 4.5 km/h in two speeds. Slew 9 to 10 rpm. Bucket 0.04 to 0.16 m3 (3.5 t: 0.10 m3). Fuel tank 25 to 70 L. Ground pressure 28 to 35 kPa. Breakout at the bucket about 9 kN per tonne.",
        look: "Rubber tracks with moulded lugs; cast swing bracket; boom cylinder under or over the boom (one); hoses over the boom in clamps, one open loop across each joint; work light on the boom; canopy or cab; travel levers with pedals between the operator's feet; two joystick consoles on the seat's arms; blade lever at the right.",
        stages: "1 undercarriage: carbody, two track frames, tracks with sprocket, idler and rollers, the blade on its arms with its cylinder. 2 house on the slew ring: house shell with counterweight band, floor. 3 canopy or cab with the operator station (seat, consoles, levers, pedals, display). 4 swing bracket, boom, stick, links, bucket, each on its pin, then the cylinders, the boom swing cylinder too. 5 hoses (stick_port_1/2 on the boom to the stick cylinder, bucket_port_1/2 on the stick to the bucket cylinder), lights, beacon, mirrors, handles, steps, exhaust, bolts.",
    },
    Guide {
        keys: &["excavator", "digger", "crawler excavator"],
        title: "Crawler excavator (7 to 100 t)",
        sizes: "By operating weight W in tonnes (interpolate):\n\
| W | transport length | width | cab height | track length on ground | shoe width | tail radius | boom | stick | bucket |\n\
|---|---|---|---|---|---|---|---|---|---|\n\
| 8 | 6.3 m | 2.3 m | 2.7 m | 2.2 m | 0.45 m | 1.8 m | 3.7 m | 1.7 m | 0.28 m3 |\n\
| 14 | 7.7 m | 2.6 m | 2.8 m | 2.9 m | 0.5 to 0.7 m | 2.2 m | 4.6 m | 2.5 m | 0.6 m3 |\n\
| 21 | 9.5 m | 2.8 to 3.0 m | 3.0 m | 3.4 m | 0.6 m | 2.8 m | 5.7 m | 2.9 m | 1.0 m3 |\n\
| 36 | 11.2 m | 3.2 to 3.4 m | 3.2 m | 4.0 m | 0.6 to 0.8 m | 3.5 m | 6.5 m | 3.2 m | 1.9 m3 |\n\
| 50 | 12.0 m | 3.4 to 3.6 m | 3.3 m | 4.4 m | 0.6 to 0.9 m | 3.7 m | 7.0 m | 3.4 m | 2.8 m3 |\n\
| 90 | 14.0 m | 4.3 m | 3.7 m | 5.1 m | 0.65 to 0.9 m | 4.6 m | 8.0 m | 3.6 m | 5.0 m3 |\n\
Proportions: cab front-left of the house, boom foot beside it on the centreline; engine across the rear under a hood with a counterweight behind (counterweight 15 to 20 % of W); steel triple-grouser shoes; two boom cylinders side by side, one stick cylinder on top of the boom, one bucket cylinder on top of the stick with an H-link and two side links; 1 or 2 carrier rollers and 6 to 9 bottom rollers a side.",
        numbers: "Engine about 5.2 kW per tonne (21 t: 110 to 125 kW; 36 t: 200 kW; 90 t: 400 kW). Hydraulics 34 to 38 MPa, flow about 20 L/min per tonne in two pumps (21 t: 2 x 220 L/min). Travel 3.3 / 5.5 km/h. Slew 9 to 12 rpm (large: 6 to 8). Fuel about 19 L per tonne. Ground pressure 40 to 80 kPa.",
        look: "Welded box boom with a gooseneck and visible weld lines; cast pin bosses with keeper plates; hoses and steel lines along the boom's top and sides in clamps; handrails and a walkway on the house; grilles in front of dark cores at the rear; mirrors, work lights on boom and cab; catwalk steps on the track frames.",
        stages: "1 undercarriage: carbody, two track frames, tracks. 2 house: shell, counterweight, covers with grilles, walkway and rails. 3 cab with the operator station. 4 boom, stick, links, bucket on their pins, then cylinders. 5 hoses, lights, mirrors, handles, steps, exhaust, bolts.",
    },
    Guide {
        keys: &["dump truck", "tipper", "single-axle dump", "tandem dump", "truck"],
        title: "Dump truck (rigid, road-going)",
        sizes: "| type | gross weight | length | width | cab height | wheelbase | body (inside) | payload | tyres |\n\
|---|---|---|---|---|---|---|---|---|\n\
| single rear axle | 12 to 15 t | 6.5 to 7.5 m | 2.45 m | 2.8 to 3.0 m | 3.9 to 4.5 m | 3.0 to 3.7 m x 2.2 m x 0.7 to 1.0 m, 4 to 6 m3 | 5 to 8 t | 11R22.5: 1.05 m dia, 0.28 m wide; duals at the rear |\n\
| tandem rear axle | 24 to 30 t | 7.5 to 8.5 m | 2.5 to 2.6 m | 3.0 to 3.2 m | 4.6 to 5.2 m to the tandem's centre, axles 1.3 to 1.4 m apart | 4.3 to 4.9 m x 2.3 m x 1.0 to 1.4 m, 9 to 12 m3 | 13 to 16 t | 11R22.5 or 12R22.5 (1.08 m); duals on both rear axles |\n\
| tri-axle | 32 to 36 t | 8.5 to 9.5 m | 2.6 m | 3.2 m | as tandem plus a lift axle ahead | 5.2 to 5.8 m, 12 to 15 m3 | 18 to 20 t | as tandem |\n\
Proportions: conventional cab (hood ahead of the cab, hood 1.6 to 2.3 m long, front axle under the hood's rear half) or cab-over; frame rails 0.86 m apart, top of frame 1.0 to 1.1 m; body floor at 1.3 to 1.5 m; cab guard reaching over the cab's rear half; front overhang 1.0 to 1.4 m; ground clearance 0.25 to 0.3 m at the axles; body tips to 45 to 50 deg about a hinge at the frame's rear end.",
        numbers: "Engine 160 to 260 kW (single axle), 260 to 370 kW (tandem); torque 900 to 2500 N m. Top speed 90 to 105 km/h. Hoist: front telescopic, or direct cylinders under the body (no scissor links: they do not work in a pack), 14 to 17 MPa. Fuel 190 to 380 L. Brakes: air. Turning circle 15 to 20 m.",
        look: "Crowned hood with a grille of slats in front of a dark radiator core, headlamps in pockets; round-topped front fenders; mirrors on arms; exhaust stack behind the cab with an open bore; fuel tank and steps under the cab; ribbed body sides with a top rail, tailgate on top pivots with chains or latches; mud flaps; rear lamps on the frame.",
        stages: "1 chassis: frame rails with cross-members, axles, springs, wheels (singles in front, duals behind). 2 cab and hood with fenders, the interior (seat, steering wheel, dash). 3 dump body on its rear hinge with the hoist cylinder, tailgate on its pivots. 4 tanks, steps, exhaust, mirrors, lamps, mud flaps, hoses, bolts.",
    },
    Guide {
        keys: &["trailer", "dump trailer", "equipment trailer", "tandem trailer"],
        title: "Trailer (bumper-pull or gooseneck, tandem or single axle)",
        sizes: "| type | gross weight | deck or body length | width over fenders | deck or floor height | body sides | payload | tyres |\n\
|---|---|---|---|---|---|---|---|\n\
| tandem dump trailer | 4.5 to 6.4 t (10 to 14 000 lb) | 3.7 to 4.3 m (12 to 14 ft) | 2.1 to 2.44 m, box 1.8 to 2.1 m inside | 0.75 to 0.9 m | 0.6 to 0.9 m | 3.2 to 4.5 t | ST235/80R16: 0.78 m dia, 0.24 m wide |\n\
| single-axle dump trailer | 2.3 to 3.2 t | 2.4 to 3.0 m | 1.5 to 1.8 m | 0.65 m | 0.45 to 0.6 m | 1.5 to 2.2 t | ST205/75R15: 0.69 m dia |\n\
| tandem equipment trailer | 4.5 to 7.5 t | 4.9 to 7.3 m | 2.44 to 2.59 m | 0.55 to 0.9 m | none; ramps or tilt | 3.5 to 6 t | as tandem dump |\n\
Proportions: A-frame tongue 1.2 to 1.5 m ahead of the body to a 2 5/16 in ball coupler or pintle ring at 0.45 to 0.55 m; a jack on the tongue; axles 0.85 to 0.9 m apart, the pair centred a little behind the body's middle (10 to 15 % of the weight on the tongue); round-topped or tread-plate fenders over both wheels; body tips about a rear hinge to 45 deg. Real ones mostly use a scissor hoist, but game packs have no linkages, so draw one or two direct cylinders from the frame to the body: foot low on the frame about 0.3 to 0.4 of the body's length ahead of the hinge, rod pin under the floor further forward, so that closed length is a little over half the open one.",
        numbers: "Hoist: 12 V electric-over-hydraulic pump with a battery in a tongue box, 17 to 21 MPa, one or two direct cylinders (no scissor links: they don't work in a pack). Electric or surge brakes on both axles. No engine: leave engine fields out.",
        look: "Formed top rail and ribbed sides; tailgate that both spreads (top pivots) and swings (barn doors); tarp roller at the front; tongue box; safety chains and breakaway cable; D-rings; stake pockets; lamps in the rear posts; slipper-spring or torsion axles; spare wheel on some.",
        stages: "1 frame: tongue, coupler, jack, main rails and cross-members, axles on springs, wheels, fenders. 2 body on its rear hinge with the hoist, tailgate on its pivots. 3 tongue box, chains, lamps, tarp roller, D-rings, bolts.",
    },
    Guide {
        keys: &["wheel loader", "front loader", "articulated loader", "payloader"],
        title: "Wheel loader (articulated, Z-bar)",
        sizes: "| W | length, bucket down | width | cab height | wheelbase | bucket | tyres |\n\
|---|---|---|---|---|---|---|\n\
| 6 t | 5.8 m | 2.1 m | 2.9 m | 2.3 m | 1.0 m3 | 17.5R25: 1.35 x 0.45 m |\n\
| 13 t | 7.4 m | 2.5 m | 3.3 m | 3.0 m | 2.3 m3 | 20.5R25: 1.49 x 0.52 m |\n\
| 18 t | 8.3 m | 2.8 to 2.9 m | 3.4 m | 3.3 to 3.4 m | 3.3 m3 | 23.5R25: 1.6 x 0.6 m |\n\
| 30 t | 9.4 m | 3.2 m | 3.6 m | 3.7 m | 5 m3 | 26.5R25: 1.75 x 0.67 m |\n\
Proportions: the articulation pin exactly midway between the axles, 37 to 40 deg each way; bucket a little wider than the tyres (0.05 to 0.1 m); hinge pin 3.9 to 4.1 m up at full lift, dump 45 to 50 deg there; cab on the rear frame just behind the articulation; hood behind it to a counterweight 0.45 m above the ground.",
        numbers: "About 10 kW per tonne (18 t: 140 to 170 kW diesel). Hydraulics 21 to 31 MPa, 12 to 15 L/min per tonne. 35 to 40 km/h. Breakout about 9 kN per tonne. Fuel 15 L per tonne. Lift about 6 s, dump 1.5 s, lower 3.5 s.",
        look: "Z-bar: one bucket cylinder on top, a cast bellcrank on the arms' cross tube, one link down to the bucket; two thick plate arms; tower between the front wheels with the arms' pins at its top; deep-lug rock tyres on dished rims; planetary hubs; hood with louvred side doors and a rear grille; counterweight across the full width with a tow pin; ladder, platform and handrails; fenders over all four wheels; lamps on stalks at the front.",
        stages: "1 loader_rear as the root with the cab_shell, operator_station and steering_wheel at cab_mount; loader_front on the articulation hinge (axis z, contacts pin at both hitch heights); four tyres (tread rock) at the wheel anchors. 2 loader_arms on arm_pivot, loader_bucket on tip, bellcrank with follow `reach` to the bucket's link pin, loader_link with follow `aim` at the bellcrank. 3 cylinders: lift_l/r, steer_l/r (pair crosswise), bucket cylinder to the bellcrank's top. 4 hoses (4 across the articulation at 1.0 m up, from the front frame's rear face at x about 0.35 to the rear frame's front face at x about -0.45, dir pointing at the gap and a little down, z -0.25, so that the slack hangs; two to each lift cylinder from the front frame's side, two to the bucket cylinder from inside the tower plates), beacon, work lights, mirrors. FOR A PACK the game has no linkages, so build it from the start without bellcrank and loader_link: loader_arms with crank [1.3, -0.85], loader_bucket on a hinge y -22 to 115, and the bucket cylinder straight from the arms' crank anchor to the bucket's link_pin (radius 0.075, lever bucket; its hose pair from the arms); loader_front bucket_lug false. The lift cylinders' lever is boom, the steering's steer.",
    },
    Guide {
        keys: &["skid steer", "compact track loader", "ctl", "loader"],
        title: "Skid steer and compact track loaders",
        sizes: "2.6 to 5.5 t; 3.4 to 3.9 m long with bucket, 1.5 to 2.0 m wide, 2.0 to 2.15 m high; rated load 0.6 to 1.6 t; wheels 10-16.5 or 12-16.5 (0.78 to 0.84 m), or rubber tracks 0.32 to 0.45 m wide with 1.4 to 1.7 m on the ground.",
        numbers: "35 to 80 kW, 23 to 28 MPa, standard flow 65 to 90 L/min, high flow 110 to 150 L/min, 11 to 18 km/h.",
        look: "Lift arms pivoted at the top rear of the frame running forward past both sides of the cab; cab with a barred front and side screens, entered over the bucket; quick coupler plate; rear door with a grille; aux couplers on the left arm.",
        stages: "1 frame with wheels or tracks. 2 cab with the seat and levers. 3 lift arms, coupler and bucket on their pins, then cylinders. 4 hoses, lights, handles, steps, bolts.",
    },
    Guide {
        keys: &["dozer", "bulldozer", "crawler dozer", "crawler tractor"],
        title: "Crawler dozer (8 to 40 t)",
        sizes: "| W | length with blade | width over tracks | cab height | track on ground | gauge | shoe | blade |\n\
|---|---|---|---|---|---|---|---|\n\
| 9 t | 4.4 m | 2.3 m | 2.8 m | 2.3 m | 1.75 m | 0.51 m | 2.7 x 1.1 m |\n\
| 20 t | 5.4 to 5.9 m | 2.6 to 2.9 m | 3.2 to 3.3 m | 2.9 to 3.2 m | 2.0 to 2.1 m | 0.56 to 0.61 m | 3.3 to 3.4 x 1.3 m |\n\
| 38 t | 7.3 m | 3.1 m | 3.6 m | 3.5 m | 2.4 m | 0.61 m | 4.3 x 1.7 m |\n\
Proportions: the track 55 % of the length and about 1.1 m high; blade ahead of the tracks, wider than them; push arms outside the track frames from trunnions a little behind the middle; cab over the rear half, engine hood narrow so the operator sees the blade's ends.",
        numbers: "About 6.5 to 7 kW per tonne (20 t: 130 to 150 kW). Hydraulics 20 to 27 MPa. 3 speeds, 3.5 to 11 km/h. Blade (20 t): 5 to 6 m3, lifts 1.0 to 1.2 m, digs 0.45 to 0.55 m, tilts 0.7 to 0.8 m. Ground pressure 50 to 60 kPa.",
        look: "Single-grouser steel shoes on a sealed chain, segmented sprocket at the rear, 7 to 8 bottom rollers, 1 or 2 carriers, track guards; curved blade with bolted cutting edges and corner bits worn bright, ribbed box back; two lift cylinders held at mid-length in yokes beside the radiator, one tilt cylinder on the right arm; perforated engine doors, exhaust stack and pre-cleaner on the hood.",
        stages: "1 dozer_hull as the root with two track_frame details and a machine `tracks` entry (style single_grouser) each side; the wheels are your own parts with spins_with. Sizes that fit each other at 20 t: track_frame length 2.9, sprocket_diameter 0.86, idler_diameter 0.72, roller_diameter 0.2, rollers 7, carriers 2, carrier_diameter 0.16, shoe_pitch 0.19, shoe_height 0.1, beam_width 0.34, beam_height 0.2, idler_width 0.34, roller_width 0.34, hub_clear 0.1; sprocket teeth 14, width 0.075, hub_width 0.2; idler width 0.34; track_roller 0.2 x 0.34, carriers 0.16 x 0.32; dozer_hull frame_z [0.357, 0.557] (bottom = shoe_height + 0.26 x shoe_pitch + roller_diameter + 0.008, top = bottom + beam_height), sprocket_z = sprocket_axle's z, other sizes default; tracks shoe_width 0.56, grouser_height 0.1. Scale them together for another weight; the sprocket stays under 0.9 m. 2 cab_shell and operator_station. 3 push_arms on their trunnions, push_blade on the arms, then cylinders: lift_l/r with trunnion 0.55 and radius 0.06, tilt radius 0.055. Lift that works at 20 t: push_arms length 2.45, drop = push_pin height - 0.32, hinge -17 to 7; push_blade width 3.26, height 1.38, lift [0.66, 0.36]. 4 hoses (from the hull's lift_port_l/r and the push arms' tilt_port_l/r to the cylinders), lights, handles, steps. A ripper has no ready-made piece: draw it, or leave it off. A dozer is modelled, reviewed and exported as GLB (export_model); the game's own rules refuse it as a pack machine, so it gets no game block.",
    },
    Guide {
        keys: &["articulated dump truck", "articulated hauler", "articulated truck", "articulated dumper", "adt", "haul truck", "six wheel dump"],
        title: "Articulated dump truck (six wheels)",
        sizes: "| payload | length | width | cab height | body rim | tyres | body |\n\
|---|---|---|---|---|---|---|\n\
| 24 t | 9.5 to 9.9 m | 2.8 to 2.9 m | 3.4 m | 2.8 m | 23.5R25: 1.6 x 0.6 m | 13 to 15 m3 heaped |\n\
| 28 t | 10.0 to 10.3 m | 2.9 to 3.0 m | 3.5 m | 2.9 m | 23.5R25 or 750/65R25 | 16 to 17.5 m3 |\n\
| 40 t | 11.0 to 11.3 m | 3.4 m | 3.7 to 3.8 m | 3.4 m | 29.5R25: 1.87 x 0.75 m | 24 m3 |\n\
Proportions: tractor a third of the length, front axle under the hood's rear; articulation pin just behind the cab, 42 to 45 deg each way, with a drum behind it that lets the halves roll; the two rear axles 1.05 tyre diameters apart; body floor slopes down to the front and the tail rises like a chute, so no tailgate; tips to 68 to 72 deg about a hinge behind the last axle.",
        numbers: "About 11 kW per tonne of payload (28 t: 230 to 260 kW). 50 to 55 km/h. Hoist 2 cylinders, 21 to 28 MPa, raises in 12 s, lowers in 9 to 10 s. Fuel 300 to 480 L. Turning circle 15 to 17 m.",
        look: "Sloping hood, wide bumper with lamps; cab on the centreline; steering cylinders each side of the articulation; round oscillation drum with a ring of bolts; ribbed body with chined floor, leaning front wall, rock guard behind the cab, worn bright inside; walking beams between the rear wheels; deep-lug tyres all alike, singles.",
        stages: "1 hauler_tractor as the root with cab_shell, operator_station and steering_wheel at cab_mount; hauler_frame on the articulation (axis z, contacts pin at both hitch heights); six tyres (tread rock). 2 haul_body on body_hinge (axis y, -68 to 0). 3 cylinders: steer_l/r (pair crosswise), hoist_l/r (pair parallel). 4 hoses (4 or more across the articulation, two to each hoist and steering cylinder), beacon, work lights, mirrors. FOR A PACK: controls truck, no wheel steers (the hinge does, lever steer on both steering cylinders), every wheel drives, the rear four have frame = the rear frame's body; the bed's tip.max_deg is at most 60 whatever the hinge allows.",
    },
    Guide {
        keys: &["wash plant", "gold wash", "trommel", "gold plant", "washplant", "placer"],
        title: "Small gold wash plant (trommel and sluice)",
        sizes: "| throughput | drum | drum tilt | hopper | sluice | overall |\n\
|---|---|---|---|---|---|\n\
| 5 t/h | 0.6 x 1.8 m | 4 to 6 deg | 0.9 x 1.2 m | 0.45 x 2.4 m | 4.5 x 1.5 x 2.2 m |\n\
| 15 to 20 t/h | 0.9 x 2.4 m | 4 to 6 deg | 1.45 x 1.9 m | 0.9 x 3 m | 7.5 x 2.9 x 3.6 m |\n\
| 50 t/h | 1.2 x 4.5 m | 3 to 5 deg | 2.4 x 3.0 m | two of 1.2 x 5 m | 12 x 3.5 x 4.5 m |\n\
Proportions: hopper's rim low enough for the loader or excavator that feeds it; screen over 55 to 60 % of the drum, scrubber before it; holes 10 to 25 mm on a real one (a game model shows larger ones, 40 to 50 mm); sluice falls 1 in 8 (7 deg).",
        numbers: "Drum 12 to 25 rpm (about 40 % of the speed where the load would stick to the wall), 2 to 5 kW gear motor. Water 10 to 15 L/min per kg/min fed: 15 t/h needs 1500 to 2500 L/min at 0.2 to 0.3 MPa, 7.5 to 15 kW pump.",
        look: "Welded skid on I-beam runners; plate hopper with grizzly bars that shed large stones; steel rings on rubber and steel rollers; spray pipe through the drum with nozzles; catch pan under the screen to a sluice with angle riffles over matting; chute that throws washed stones clear; walkway with rails; pump with thick suction hose; control box with a red stop.",
        stages: "1 wash_frame as the root with wash_hopper, sluice and water_pump at its anchors as further details. 2 trommel at its anchor on a hinge along the drum's axis, 0 to 360, contact `meshes` with the frame. 3 hoses: pump to the hopper's spray_in and the frame's spray_in, thick suction hose out over the ground with a strainer on its end (hose `ends`: camlock, clamp, strainer); gentle sweeps (6 x diameter). To tow it, and to make a pack of it (the game has no standing machines: kind trailer; the drum is a motor with lever aux1; it stands raised on its pinned legs by itself), give wash_frame an `axle`, tyres at hub_l/r and a trailer_coupler at tongue. The hopper's `leg` = the frame's `hopper` z less its `runner_top` z. The coupler end is at -X but the game's front is +X, so for a pack build it turned from the first stage on (or turn it before exporting): every detail of the root part to (-x, -y, z) with 180 more on its last rotation angle, the trommel's part position the same way, its details 180 more too, and its hinge axis's x negated. 4 lights, signs without words, tools.",
    },
];

/// What separates a replica from a game model, whatever the machine: each
/// line is a fault strict reviewers kept finding.
const FINISH: &str = "WHAT EVERY FINISHED MACHINE HAS (reviewers mark each one missing as a fault)\n\
- A moving hose pair (machine `hoses`, 0.02 to 0.026 m on big machines, 0.012 on minis) to the ports `base` and `head` of every hydraulic cylinder, from the piece's own port anchors where it has them, and 4 or more across an articulation. A cylinder without hoses can't work, and everyone sees it. (A pack leaves moving hoses out by itself: keep them in the model.)\n\
- Triangles, so the sum stays under 300,000: ready-made pieces tell theirs through piece_anchors; beyond them a cab lining costs about 13,000, a seat 16,000, a tyre 6,000 to 10,000, a work_light 5,000, a cylinder 5,000, a sign up to 1,200.\n\
- Two or three colours: body paint, dark grey for frame, cab frame and counterweight (roles chassis, weight, frame, door), black for steps, rails and grilles, and rims in their own colour. One paint over everything looks like a toy.\n\
- Large cab glass (cab_shell full_glass, wipers, roof_thickness 0.13), mirrors both sides, two or more work lights, a beacon.\n\
- 6 to 15 `decal` signs without words: crush at every pinch point both sides, hot by the exhaust, no_step on the hood, tie_down and lift at the lugs, fuel by the filler, grease at the pins, one data_plate. Yellow base for crush, hot and warning, white for the rest. 0.05 to 0.12 m, level in the rest pose, on flat faces, clear of seams.\n\
- Pins in steel with their keepers in the part's paint; cutting edges, teeth, bucket and body insides in bare steel or a `worn` material.\n\
- bake_textures as the last step: wear, soil and scouring go where the machine works. Before it everything looks new and plain.";

/// The guide for a class named in free words ("3.5 tonne mini excavator").
pub fn class_guide(query: &str) -> String {
    let q = query.to_lowercase();
    let best = GUIDES
        .iter()
        .filter_map(|g| {
            g.keys
                .iter()
                .filter(|k| q.contains(*k))
                .map(|k| k.len())
                .max()
                .map(|n| (n, g))
        })
        .max_by_key(|x| x.0);
    let Some((_, g)) = best else {
        return format!(
            "No guide for `{query}`. There are guides for: {}. For another machine, work from the real machine's published dimensions (ask the user, or use research with their own key) and build in the same order: what stands on the ground first, then the body, the operator's place, the working parts on their pins with their cylinders, then hoses and details.",
            GUIDES.iter().map(|g| g.title).collect::<Vec<_>>().join("; ")
        );
    };
    format!(
        "{}\n\nTYPICAL SIZES\n{}\n\nTYPICAL NUMBERS (for the game block; pick inside the range for the size asked for, and leave a field out when it does not apply)\n{}\n\nWHAT MAKES IT LOOK REAL\n{}\n\nBUILD IN THIS ORDER, saving after each stage (set_custom_machine for the first, edit_custom_machine to add): {}\n\n{FINISH}\n\nUse the ready-made pieces (get_schema of `pieces`) for every part they cover; draw shapes only for what they do not. After each stage: render_view. After the last: review_machine, at least two passes.",
        g.title, g.sizes, g.numbers, g.look, g.stages
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closest_class_answers() {
        assert!(class_guide("a realistic 3.5 tonne mini excavator").starts_with("Mini excavator"));
        assert!(class_guide("21 t excavator").starts_with("Crawler excavator"));
        assert!(class_guide("single-axle dump truck").starts_with("Dump truck"));
        assert!(class_guide("tandem dump trailer").starts_with("Trailer"));
        assert!(class_guide("18 t wheel loader").starts_with("Wheel loader"));
        assert!(class_guide("skid steer loader").starts_with("Skid steer"));
        assert!(class_guide("20 t crawler dozer").starts_with("Crawler dozer"));
        assert!(class_guide("28 t articulated dump truck").starts_with("Articulated dump truck"));
        assert!(class_guide("small gold wash plant").starts_with("Small gold wash plant"));
        assert!(class_guide("submarine").starts_with("No guide"));
    }
}
