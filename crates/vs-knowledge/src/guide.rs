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
        stages: "1 undercarriage: carbody, two track frames, tracks with sprocket, idler and rollers, the blade on its arms with its cylinder. 2 house on the slew ring: house shell with counterweight band, floor. 3 canopy or cab with the operator station (seat, consoles, levers, pedals, display). 4 swing bracket, boom, stick, links, bucket, each on its pin, then the cylinders. 5 hoses, lights, beacon, mirrors, handles, steps, exhaust, bolts.",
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
        keys: &["wheel loader", "loader", "skid steer", "compact track loader", "ctl"],
        title: "Loaders",
        sizes: "Wheel loader by weight: 6 t: 5.8 m long, 2.1 m wide, 2.9 m high, bucket 1.0 m3, tyres 17.5R25 (1.35 m). 13 t: 7.4 m, 2.5 m, 3.3 m, 2.3 m3, 20.5R25 (1.49 m). 19 t: 8.3 m, 2.9 m, 3.4 m, 3.3 m3, 23.5R25 (1.62 m). 30 t: 9.4 m, 3.2 m, 3.6 m, 5 m3, 26.5R25 (1.75 m). Articulated in the middle, 37 to 40 deg each way; wheelbase 0.4 x length.\nSkid steer / compact track loader: 2.6 to 5.5 t; 3.4 to 3.9 m long with bucket, 1.5 to 2.0 m wide, 2.0 to 2.15 m high; rated load 0.6 to 1.6 t; wheels 10-16.5 or 12-16.5 (0.78 to 0.84 m), or rubber tracks 0.32 to 0.45 m wide with 1.4 to 1.7 m on the ground.",
        numbers: "Wheel loader: about 10 kW per tonne, hydraulics 20 to 31 MPa, 35 to 40 km/h. Skid steer / CTL: 35 to 80 kW, 23 to 28 MPa, standard flow 65 to 90 L/min, high flow 110 to 150 L/min, 11 to 18 km/h.",
        look: "Z-bar or parallel linkage with a bellcrank; cab with glass to the floor in front; rear hood with side grilles and a counterweight; ladders and rails both sides; fenders over all four wheels.",
        stages: "1 rear frame with axle and wheels, front frame with axle and wheels on the articulation pins (or the single frame with tracks). 2 hood, counterweight, cab with the operator station. 3 lift arms, linkage, bucket on their pins, then cylinders. 4 hoses, lights, mirrors, ladders, rails, bolts.",
    },
];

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
        "{}\n\nTYPICAL SIZES\n{}\n\nTYPICAL NUMBERS (for the game block; pick inside the range for the size asked for, and leave a field out when it does not apply)\n{}\n\nWHAT MAKES IT LOOK REAL\n{}\n\nBUILD IN THIS ORDER, saving after each stage (set_custom_machine for the first, edit_custom_machine to add): {}\nUse the ready-made pieces (get_schema of `pieces`) for every part they cover; draw shapes only for what they do not. After each stage: render_view. After the last: review_machine, at least two passes.",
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
        assert!(class_guide("submarine").starts_with("No guide"));
    }
}
