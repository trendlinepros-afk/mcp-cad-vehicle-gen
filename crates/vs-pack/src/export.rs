//! A part-by-part machine and its game block, as a Dirt Digger pack.
//!
//! - Axes: the Studio's (x forward, y left, z up) become the file's
//!   (y, z, x). Nodes are unrotated; rest rotations are in the vertices.
//! - Bodies: each hinged part is a body (or the game block groups parts
//!   into named bodies); parts that don't move join the body they hang on.
//!   Cylinder barrels and rods and wheels are drawn bodies.
//! - Places: PIN_, CYL_, WHL_, TRACK_, SEAT, CAM_, EXIT_, LAMP_ and the
//!   game block's own places, each on its body.
//! - Materials: clean names that pick the game's finish and wear; flat
//!   colours, no pictures.
//! - Collision: convex hulls per body (see [`crate::hull`]).

use std::collections::{BTreeMap, HashMap};
use std::io::Write;

use glam::{DVec3, Mat4, Quat, Vec3};
use serde_json::{json, Map, Value};
use vs_parts::custom::CustomMachine;
use vs_scene::{Finish, Joint, Scene};

use crate::glb::{Doc, GNode, Mat, Prim};
use crate::hull::{body_hulls, Piece};
use crate::spec::{id_ok, node_name, GameSpec, Kind};

/// Studio (x forward, y left, z up) to the file's axes.
pub fn to_file(v: Vec3) -> Vec3 {
    Vec3::new(v.y, v.z, v.x)
}

/// A finished export.
pub struct Exported {
    pub zip: Vec<u8>,
    /// Side files (name, bytes) for `<id>_source/`.
    pub side: Vec<(String, Vec<u8>)>,
    pub sheet: Value,
    pub report: Value,
}

/// Values the game needs that the project doesn't have yet, by name.
#[derive(Debug, Clone, PartialEq)]
pub struct Missing(pub Vec<String>);

impl std::fmt::Display for Missing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the game block is missing: {}", self.0.join("; "))
    }
}

#[derive(Debug, Clone)]
struct BodyPlan {
    name: String,
    parent: Option<usize>,
    /// The part whose origin is the pivot (None: the model's origin).
    pivot: Option<usize>,
    drawn: bool,
    /// A wheel: turns about the middle of its geometry.
    wheel: bool,
    mass: Option<f64>,
    /// The hinge turning it (scene node index).
    hinge: Option<usize>,
}

struct Plan {
    bodies: Vec<BodyPlan>,
    /// Body of each scene node (None: left out).
    of_node: Vec<Option<usize>>,
    merged: BTreeMap<String, Vec<String>>,
    /// The wheels the game draws for moving tracks (None: none drawn).
    wheels: Option<crate::tracks::DrawnWheels>,
}

/// The pose a machine is exported in: hinges at zero (their own start goes
/// in `start_deg`).
fn rest_world(scene: &Scene) -> Vec<Mat4> {
    scene.world_transforms(&crate::cyl::rest_pose(scene))
}

fn part_index(m: &CustomMachine) -> HashMap<&str, usize> {
    m.parts
        .iter()
        .enumerate()
        .map(|(i, p)| (p.name.as_str(), i))
        .collect()
}

/// Which body each part of the machine goes in.
fn plan(scene: &Scene, m: &CustomMachine, spec: &GameSpec) -> Result<Plan, Missing> {
    let mut problems = Vec::new();
    let parts = part_index(m);
    let node_of_part: Vec<Option<usize>> = m
        .parts
        .iter()
        .map(|p| scene.nodes.iter().position(|n| n.name == p.name))
        .collect();
    let explicit: HashMap<&str, &str> = spec
        .bodies
        .iter()
        .flat_map(|(b, body)| body.parts.iter().map(move |p| (p.as_str(), b.as_str())))
        .collect();
    for p in explicit.keys() {
        if !parts.contains_key(p) {
            problems.push(format!("bodies: no part named `{p}`"));
        }
    }
    let wheel_parts: HashMap<&str, usize> = spec
        .wheels
        .iter()
        .enumerate()
        .filter_map(|(i, w)| w.part.as_deref().map(|p| (p, i)))
        .collect();
    for w in &spec.wheels {
        match (&w.part, w.point) {
            (Some(p), _) if !parts.contains_key(p.as_str()) => {
                problems.push(format!("wheels: no part named `{p}`"))
            }
            (None, None) => problems.push(
                "wheels: each wheel needs its `part` (drawn) or its `point` (the game draws it)"
                    .into(),
            ),
            _ => {}
        }
    }
    // Moving tracks: one sprocket, idler and roller are drawn bodies of
    // their own and their twins are left out; the shoes too.
    let wheels = (spec.kind == Kind::Tracked && !spec.static_tracks && !m.tracks.is_empty())
        .then(|| crate::tracks::drawn_wheels(scene, m, &rest_world(scene)));
    let track_part = |i: usize| {
        wheels.as_ref().is_some_and(|w| {
            [w.sprocket, w.idler, w.roller].contains(&Some(i)) || w.left_out.contains(&i)
        })
    };
    let mut bodies: Vec<BodyPlan> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut body_of_part: Vec<usize> = vec![usize::MAX; m.parts.len()];
    let mut merged: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let root_name = m
        .parts
        .first()
        .and_then(|p| explicit.get(p.name.as_str()).map(|s| s.to_string()))
        .unwrap_or_else(|| "Chassis".into());
    let new_body = |bodies: &mut Vec<BodyPlan>,
                    by_name: &mut HashMap<String, usize>,
                    name: String,
                    parent: Option<usize>,
                    pivot: Option<usize>,
                    drawn: bool| {
        let mass = spec.bodies.get(&name).and_then(|b| b.mass_kg);
        // Drawn by the game block's say-so, or a wheel.
        let declared = spec.bodies.get(&name).is_some_and(|b| b.drawn);
        bodies.push(BodyPlan {
            name: name.clone(),
            parent,
            pivot,
            drawn: drawn || declared,
            wheel: drawn,
            mass: if drawn || declared { None } else { mass },
            hinge: None,
        });
        by_name.insert(name, bodies.len() - 1);
        bodies.len() - 1
    };
    for (i, p) in m.parts.iter().enumerate() {
        let parent_body = p
            .parent
            .as_deref()
            .and_then(|n| parts.get(n))
            .map(|&pi| body_of_part[pi]);
        let hinged = p.hinge.is_some();
        let b = if i == 0 {
            new_body(
                &mut bodies,
                &mut by_name,
                root_name.clone(),
                None,
                None,
                false,
            )
        } else if wheel_parts.contains_key(p.name.as_str()) {
            let frame = spec.wheels[wheel_parts[p.name.as_str()]]
                .frame
                .as_ref()
                .and_then(|f| by_name.get(f).copied())
                .or(parent_body)
                .unwrap_or(0);
            new_body(
                &mut bodies,
                &mut by_name,
                node_name(&p.name),
                Some(frame),
                Some(i),
                true,
            )
        } else if let Some(&b) = explicit.get(p.name.as_str()) {
            match by_name.get(b) {
                Some(&k) => {
                    if hinged {
                        if bodies[k]
                            .pivot
                            .is_some_and(|pv| m.parts[pv].hinge.is_some())
                            || k == 0
                        {
                            problems.push(format!(
                                "bodies.{b}: two hinged parts (`{}` and another); a body turns on one pin",
                                p.name
                            ));
                        } else {
                            bodies[k].pivot = Some(i);
                            bodies[k].parent = parent_body;
                        }
                    }
                    k
                }
                None => new_body(
                    &mut bodies,
                    &mut by_name,
                    b.to_string(),
                    parent_body.or(Some(0)),
                    Some(i),
                    false,
                ),
            }
        } else if hinged {
            new_body(
                &mut bodies,
                &mut by_name,
                node_name(&p.name),
                parent_body.or(Some(0)),
                Some(i),
                false,
            )
        } else {
            let k = parent_body.unwrap_or(0);
            if !track_part(i) {
                merged
                    .entry(bodies[k].name.clone())
                    .or_default()
                    .push(p.name.clone());
            }
            k
        };
        body_of_part[i] = b;
    }
    // Hinges of bodies, and bodies that can't move.
    for b in bodies.iter_mut().skip(1) {
        if b.drawn {
            continue;
        }
        match b.pivot.and_then(|pv| node_of_part[pv]) {
            Some(n) if matches!(scene.nodes[n].joint, Joint::Revolute { .. }) => b.hinge = Some(n),
            _ => problems.push(format!(
                "bodies.{}: none of its parts has a hinge, so it can't move; put its parts in the body they're fixed to",
                b.name
            )),
        }
    }
    // Every scene node to a body.
    let mut of_node: Vec<Option<usize>> = vec![None; scene.nodes.len()];
    for (pi, n) in node_of_part.iter().enumerate() {
        if let Some(n) = n {
            of_node[*n] = (!track_part(pi)).then_some(body_of_part[pi]);
        }
    }
    for (i, n) in scene.nodes.iter().enumerate() {
        if of_node[i].is_some() {
            continue;
        }
        // Track shoes: on the main body (static belt) or left out.
        if matches!(n.joint, Joint::OnPath { .. }) {
            of_node[i] = spec.static_tracks.then_some(0);
        }
    }
    let track_bodies = wheels.as_ref().map_or(0, |w| {
        1 + [w.sprocket, w.idler, w.roller].iter().flatten().count()
    });
    let count = bodies.len() + 2 * m.cylinders.len() + track_bodies;
    if count > 24 {
        problems.push(format!(
            "{count} bodies (the game takes 24: wheels, cylinder barrels and rods, and a moving track's shoe, sprocket, idler and roller included): put fixed parts in the body they hang on"
        ));
    }
    // A hinge worked through links that loses most of its travel (a scissor
    // hoist under a dump body): the pack would load but not do its work.
    for c in &m.cylinders {
        let Some((d, lo, hi)) = crate::cyl::for_game(scene, m, c).and_then(|g| g.limits) else {
            continue;
        };
        if let Joint::Revolute { min, max, .. } = scene.nodes[d].joint {
            if hi - lo < 0.5 * (max - min) {
                problems.push(format!(
                    "cylinders.{}: `{}` would turn only {:.0} of its {:.0} degrees in the game. Packs have no linkages: a cylinder pushes only the hinged parts themselves and links stay still. Run the cylinder (or a pair) straight from the parent part to `{}` and leave the links out",
                    c.name,
                    scene.nodes[d].name,
                    (hi - lo).to_degrees(),
                    (max - min).to_degrees(),
                    scene.nodes[d].name
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(Plan {
            bodies,
            of_node,
            merged,
            wheels,
        })
    } else {
        Err(Missing(problems))
    }
}

/// What the game block still needs, by name (empty: ready to export).
pub fn missing(scene: &Scene, m: &CustomMachine, spec: &GameSpec) -> Vec<String> {
    let mut out = Vec::new();
    if !id_ok(&spec.id) {
        out.push("id: 4 to 40 of a-z 0-9 _ -".into());
    }
    if spec.name.trim().is_empty() {
        out.push("name".into());
    }
    if m.parts.is_empty() {
        out.push("the machine has no parts yet".into());
        return out;
    }
    match plan(scene, m, spec) {
        Err(Missing(p)) => out.extend(p),
        Ok(plan) => {
            for b in plan.bodies.iter().filter(|b| !b.drawn) {
                if b.mass.is_none() {
                    out.push(format!("bodies.{}.mass_kg", b.name));
                }
            }
            for b in &plan.bodies {
                if let (Some(h), false) = (b.hinge, b.drawn) {
                    if let Joint::Revolute { min, max, .. } = scene.nodes[h].joint {
                        if (max - min).to_degrees() >= 359.0 && !spec.motors.contains_key(&b.name) {
                            out.push(format!("motors.{} (it turns all the way round, so a hydraulic motor turns it)", b.name));
                        }
                    }
                }
            }
        }
    }
    if !matches!(spec.kind, Kind::Trailer | Kind::Attachment) && spec.seat.is_none() {
        out.push("seat (point, camera, exit)".into());
    }
    match spec.kind {
        Kind::Wheeled if spec.wheels.is_empty() => out.push("wheels".into()),
        Kind::Tracked if m.tracks.is_empty() => {
            out.push("the machine's tracks (a tracked machine needs crawler tracks)".into())
        }
        Kind::Trailer => {
            if spec.wheels.len() < 2 {
                out.push("wheels (a trailer needs two or more: make each wheel a part of its own, named wheel_..., with the tyre in it, not a detail of the frame)".into());
            }
            if !spec.sheet.contains_key("hitch") {
                out.push("sheet.hitch (with a HITCH_ place)".into());
            }
        }
        _ => {}
    }
    out.extend(crate::numbers::sections(spec));
    for c in &m.cylinders {
        let g = spec.cylinders.get(&c.name);
        if g.and_then(|g| g.lever.as_ref()).is_none() {
            out.push(format!("cylinders.{}.lever", c.name));
        }
    }
    if (!m.cylinders.is_empty() || !spec.motors.is_empty()) && spec.system_pressure.is_none() {
        out.push("system_pressure".into());
    }
    if (!m.cylinders.is_empty() || !spec.motors.is_empty()) && spec.pump_flow.is_none() {
        out.push("pump_flow".into());
    }
    out
}

/// The game's material name for a Studio material: the words pick the
/// finish (glass, mirror, chrome, lens, rubber, else paint) and the wear.
pub fn material_name(m: &vs_scene::Material) -> String {
    let base = node_name(&m.name);
    // Words that would pick the wrong finish by accident.
    let scrub = |s: &str| -> String {
        let mut s = s.to_string();
        for (w, r) in [
            ("Glass", "Glaze"),
            ("Window", "Pane"),
            ("Windscreen", "Screen"),
            ("Windshield", "Screen"),
            ("Mirror", "Reflector"),
            ("Chrome", "Bright"),
            ("Lens", "Cover"),
            ("Lamp", "Light"),
            ("Rubber", "Elastomer"),
            ("Tyre", "Wheel"),
            ("Tire", "Wheel"),
            ("Blade", "Plate"),
            ("Cuttingedge", "Edge"),
            ("Clean", "Neat"),
            ("Nowear", "Fresh"),
            ("Worn", "Used"),
            ("Heavywear", "Used"),
        ] {
            s = s
                .replace(w, r)
                .replace(&w.to_lowercase(), &r.to_lowercase());
        }
        s
    };
    let lower = m.name.to_lowercase();
    match m.finish {
        Finish::Glass if lower.contains("mirror") => "MirrorGlass".into(),
        Finish::Glass
            if m.emissive > 0.0
                || lower.contains("lens")
                || lower.contains("lamp")
                || lower.contains("light") =>
        {
            "LampLens".into()
        }
        Finish::Glass => "CabGlass".into(),
        Finish::Chrome => "ChromeRod".into(),
        Finish::Rubber => {
            if lower.contains("tyre") || lower.contains("tire") || lower.contains("wheel") {
                "TyreRubber".into()
            } else {
                "Rubber".into()
            }
        }
        Finish::Screen => format!("{}Clean", scrub(&base)),
        Finish::Leather | Finish::Fabric | Finish::Plastic | Finish::FloorMat => {
            format!("{}Clean", scrub(&base))
        }
        _ => {
            let wear = if m.wear <= 0.05 {
                "NoWear"
            } else if m.wear <= 0.2 {
                "Clean"
            } else if m.wear <= 0.5 {
                ""
            } else if m.wear <= 0.8 {
                "Worn"
            } else {
                "HeavyWear"
            };
            format!("{}{wear}", scrub(&base))
        }
    }
}

fn linear_rgba(m: &vs_scene::Material) -> [f32; 4] {
    let c = m.base_color;
    [c[0], c[1], c[2], 1.0]
}

/// Split a body's triangles into closed shells (welded by position, joined
/// through edges two triangles share).
pub(crate) fn shells(tris: &[[DVec3; 3]]) -> Vec<Vec<[DVec3; 3]>> {
    let key = |p: DVec3| {
        [
            (p.x * 1e4).round() as i64,
            (p.y * 1e4).round() as i64,
            (p.z * 1e4).round() as i64,
        ]
    };
    let mut ids: HashMap<[i64; 3], usize> = HashMap::new();
    let tri_ids: Vec<[usize; 3]> = tris
        .iter()
        .map(|t| {
            t.map(|p| {
                let n = ids.len();
                *ids.entry(key(p)).or_insert(n)
            })
        })
        .collect();
    let mut edge: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (ti, t) in tri_ids.iter().enumerate() {
        // A strip of no width would put four triangles on its edge and tear
        // the shell apart there.
        if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
            continue;
        }
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            edge.entry((a.min(b), a.max(b))).or_default().push(ti);
        }
    }
    let mut uf: Vec<usize> = (0..tris.len()).collect();
    fn find(uf: &mut [usize], mut x: usize) -> usize {
        while uf[x] != x {
            uf[x] = uf[uf[x]];
            x = uf[x];
        }
        x
    }
    for ts in edge.values() {
        if let [a, b] = ts[..] {
            let (ra, rb) = (find(&mut uf, a), find(&mut uf, b));
            if ra != rb {
                uf[ra] = rb;
            }
        }
    }
    // In the order their first triangle comes (the same every time).
    let mut index: HashMap<usize, usize> = HashMap::new();
    let mut groups: Vec<Vec<[DVec3; 3]>> = Vec::new();
    for (i, t) in tris.iter().enumerate() {
        let r = find(&mut uf, i);
        let g = *index.entry(r).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[g].push(*t);
    }
    groups
}

/// Rotation taking the file's +Z (a lamp's beam) to `dir` (file axes).
fn aim(dir: Vec3) -> Option<[f32; 4]> {
    let d = dir.normalize_or_zero();
    if d == Vec3::ZERO || d.distance(Vec3::Z) < 1e-6 {
        return None;
    }
    let q = Quat::from_rotation_arc(Vec3::Z, d);
    Some([q.x, q.y, q.z, q.w])
}

/// Export the machine as a pack in flat colours (no pictures). `preview`
/// is a 512 x 512 PNG.
pub fn export(
    scene: &Scene,
    m: &CustomMachine,
    spec: &GameSpec,
    preview: Vec<u8>,
) -> Result<Exported, Missing> {
    export_with(scene, m, spec, preview, None)
}

/// Is this material's slot one the game textures (paint-like, not glass,
/// lamps, mirrors, chrome or rubber)?
fn takes_pictures(sm: &vs_scene::Material) -> bool {
    let name = material_name(sm).to_lowercase();
    !matches!(
        sm.finish,
        Finish::Glass | Finish::Chrome | Finish::Rubber | Finish::Screen
    ) && ![
        "glass",
        "window",
        "windscreen",
        "windshield",
        "mirror",
        "lens",
        "lamp",
        "chrome",
        "rubber",
        "tyre",
        "tire",
    ]
    .iter()
    .any(|w| name.contains(w))
}

/// Export the machine as a pack; with `tex` (the baked layers of the
/// scene, which must be the unwrapped one they were baked from), its
/// painted surfaces wear one shared set of pictures.
pub fn export_with(
    scene: &Scene,
    m: &CustomMachine,
    spec: &GameSpec,
    preview: Vec<u8>,
    tex: Option<&crate::textures::TextureInput>,
) -> Result<Exported, Missing> {
    let need = missing(scene, m, spec);
    if !need.is_empty() {
        return Err(Missing(need));
    }
    let plan = plan(scene, m, spec)?;
    let world: Vec<Mat4> = rest_world(scene);
    let node_named = |name: &str| scene.nodes.iter().position(|n| n.name == name);
    let part_world = |part: &str| -> Option<Mat4> { node_named(part).map(|n| world[n]) };
    // The model's origin is the machine's own: built standing on the
    // ground (z = 0), its middle at x = y = 0.
    let origin = Vec3::ZERO;
    let mut notes: Vec<String> = Vec::new();
    // Judged on the main body (and the wheels), not an arm reaching out.
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for (i, n) in scene.nodes.iter().enumerate() {
        if plan.of_node[i] != Some(0)
            && !matches!(n.joint, Joint::OnPath { .. })
            && !plan
                .bodies
                .iter()
                .any(|b| b.wheel && b.pivot.and_then(|pv| node_named(&m.parts[pv].name)) == Some(i))
        {
            continue;
        }
        for s in &n.surfaces {
            for p in &s.mesh.positions {
                let w = world[i].transform_point3(Vec3::from(*p));
                lo = lo.min(w);
                hi = hi.max(w);
            }
        }
    }
    // Wheels the game draws reach down by their radius.
    let default_r = spec.machine.get("wheel_radius").and_then(|v| v.as_f64());
    for w in &spec.wheels {
        if let Some(p) = w.point {
            let r = w.radius.or(default_r).unwrap_or(p[2]) as f32;
            let c = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
            lo = lo.min(c - Vec3::new(r, 0.0, r));
            hi = hi.max(c + Vec3::new(r, 0.0, r));
        }
    }
    if lo.x <= hi.x {
        let mid = (lo + hi) * 0.5;
        if lo.z.abs() > 0.1
            || mid.x.abs() > 0.25 * (hi.x - lo.x)
            || mid.y.abs() > 0.1 * (hi.y - lo.y).max(0.5)
        {
            notes.push(format!(
                "the model's origin is the machine's own (0, 0, 0): it should be on the ground under the machine's middle \
                 (the machine spans x {:.2} to {:.2}, y {:.2} to {:.2}, z from {:.2})",
                lo.x, hi.x, lo.y, hi.y, lo.z
            ));
        }
    }
    let local = |p: [f64; 3]| -> Vec3 { Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) };
    // Each body's pivot, in the Studio's world.
    let pivot: Vec<Vec3> = plan
        .bodies
        .iter()
        .map(|b| match b.pivot {
            None => m
                .parts
                .first()
                .and_then(|p| node_named(&p.name))
                .map(|n| world[n].transform_point3(Vec3::ZERO))
                .unwrap_or(origin),
            Some(pv) => {
                let n = node_named(&m.parts[pv].name).unwrap();
                if b.wheel {
                    // A wheel turns about the middle of its geometry.
                    let mut lo = Vec3::splat(f32::MAX);
                    let mut hi = Vec3::splat(f32::MIN);
                    for s in &scene.nodes[n].surfaces {
                        for p in &s.mesh.positions {
                            let w = world[n].transform_point3(Vec3::from(*p));
                            lo = lo.min(w);
                            hi = hi.max(w);
                        }
                    }
                    if lo.x <= hi.x {
                        (lo + hi) * 0.5
                    } else {
                        world[n].transform_point3(Vec3::ZERO)
                    }
                } else {
                    world[n].transform_point3(Vec3::ZERO)
                }
            }
        })
        .collect();
    let mut doc = Doc::default();
    let mut gnode_of_body = vec![0usize; plan.bodies.len()];
    for (bi, b) in plan.bodies.iter().enumerate() {
        let rel = match b.parent {
            None => pivot[bi] - origin,
            Some(p) => pivot[bi] - pivot[p],
        };
        gnode_of_body[bi] = doc.add(GNode {
            name: b.name.clone(),
            parent: b.parent.map(|p| gnode_of_body[p]),
            translation: to_file(rel).to_array(),
            ..Default::default()
        });
    }
    // Materials, by Studio index.
    let mut mat_slot: HashMap<usize, usize> = HashMap::new();
    let mut slot_for = |doc: &mut Doc, mi: usize| -> usize {
        *mat_slot.entry(mi).or_insert_with(|| {
            let sm = &scene.materials[mi];
            let mut name = material_name(sm);
            let mut k = 2;
            while doc.materials.iter().any(|x| x.name == name) {
                name = format!("{}{k}", material_name(sm));
                k += 1;
            }
            doc.materials.push(Mat {
                name,
                color: linear_rgba(sm),
                metallic: sm.metallic,
                roughness: sm.roughness,
            });
            doc.materials.len() - 1
        })
    };
    // Pictures: one sheet for every painted surface.
    let atlas = match tex {
        Some(tex) => {
            let mut keys: Vec<u64> = Vec::new();
            for (ni, n) in scene.nodes.iter().enumerate() {
                for (si, s) in n.surfaces.iter().enumerate() {
                    if takes_pictures(&scene.materials[s.material]) {
                        if let Some(k) = tex.key_of.get(&(ni, si)) {
                            if !keys.contains(k) {
                                keys.push(*k);
                            }
                        }
                    }
                }
            }
            Some(
                crate::textures::atlas(tex, &keys)
                    .map_err(|e| Missing(vec![format!("textures: {e}")]))?,
            )
        }
        None => None,
    };
    let uv_of = |ni: usize, si: usize, s: &vs_scene::Surface| -> Option<Vec<[f32; 2]>> {
        let (tex, atlas) = (tex?, atlas.as_ref()?);
        if !takes_pictures(&scene.materials[s.material]) {
            return None;
        }
        let place = tex.key_of.get(&(ni, si)).and_then(|k| atlas.place.get(k));
        let (a, ah) = (atlas.size as f32, atlas.height as f32);
        Some(match place {
            Some(&(x, y, side)) if s.mesh.uvs.len() == s.mesh.positions.len() => s
                .mesh
                .uvs
                .iter()
                .map(|uv| {
                    [
                        (uv[0] * side as f32 + x as f32) / a,
                        (uv[1] * side as f32 + y as f32) / ah,
                    ]
                })
                .collect(),
            // Not baked: the sheet's first texel.
            _ => vec![[0.5 / a, 0.5 / ah]; s.mesh.positions.len()],
        })
    };
    // Geometry of each body, per material; collision pieces per body.
    let mut tris_of_body: Vec<Vec<[DVec3; 3]>> = vec![Vec::new(); plan.bodies.len()];
    let mut tri_count: BTreeMap<String, usize> = BTreeMap::new();
    let cyl_nodes: HashMap<usize, (usize, &str)> = m
        .cylinders
        .iter()
        .flat_map(|c| {
            // The node each end rides in the game (a linkage bar's end
            // rides the body the bar reaches for).
            let (from, to) = match crate::cyl::for_game(scene, m, c) {
                Some(g) => (g.from, g.to),
                None => (
                    node_named(&c.from).unwrap_or(0),
                    node_named(&c.to).unwrap_or(0),
                ),
            };
            let b = node_named(&format!("{}_barrel", c.name)).map(|n| (n, (from, "Barrel")));
            let r = node_named(&format!("{}_rod", c.name)).map(|n| (n, (to, "Rod")));
            [b, r].into_iter().flatten()
        })
        .collect();
    let mut drawn_cyl: Vec<(String, usize, usize)> = Vec::new(); // (name, scene node, parent body)
    for (ni, node) in scene.nodes.iter().enumerate() {
        if let Some(&(rides, what)) = cyl_nodes.get(&ni) {
            let cyl = &node.name[..node.name.rfind('_').unwrap()];
            let body = plan.of_node[rides].unwrap();
            drawn_cyl.push((format!("{}_{what}", node_name(cyl)), ni, body));
            continue;
        }
        let Some(b) = plan.of_node[ni] else { continue };
        let solid = !matches!(node.joint, Joint::OnPath { .. } | Joint::Spin { .. })
            && !plan.bodies[b].drawn;
        let mut by_mat: BTreeMap<usize, Prim> = BTreeMap::new();
        for (si, s) in node.surfaces.iter().enumerate() {
            let slot = slot_for(&mut doc, s.material);
            let prim = by_mat.entry(slot).or_insert_with(|| Prim {
                material: Some(slot),
                ..Default::default()
            });
            let base = prim.positions.len() as u32;
            if let Some(uv) = uv_of(ni, si, s) {
                prim.uvs.extend(uv);
            }
            let rot = Quat::from_mat4(&world[ni]);
            for (p, nrm) in s.mesh.positions.iter().zip(&s.mesh.normals) {
                let w = world[ni].transform_point3(Vec3::from(*p));
                prim.positions.push(to_file(w - pivot[b]).to_array());
                prim.normals.push(
                    to_file(rot * Vec3::from(*nrm))
                        .normalize_or_zero()
                        .to_array(),
                );
            }
            prim.indices.extend(s.mesh.indices.iter().map(|i| i + base));
            let finish = scene.materials[s.material].finish;
            let skip = matches!(finish, Finish::Glass)
                || scene.materials[s.material]
                    .name
                    .to_lowercase()
                    .contains("mirror");
            if solid && !skip {
                for t in s.mesh.indices.chunks_exact(3) {
                    let v = |i: u32| {
                        let w =
                            world[ni].transform_point3(Vec3::from(s.mesh.positions[i as usize]));
                        to_file(w - pivot[b]).as_dvec3()
                    };
                    tris_of_body[b].push([v(t[0]), v(t[1]), v(t[2])]);
                }
            }
        }
        let gn = gnode_of_body[b];
        for (_, p) in by_mat {
            *tri_count.entry(plan.bodies[b].name.clone()).or_default() += p.triangles();
            doc.nodes[gn].mesh.push(p);
        }
    }
    // One primitive per material per body (track shoes, bolts and the like
    // come from many scene nodes).
    for gn in &mut doc.nodes {
        let mut merged: Vec<Prim> = Vec::new();
        for p in std::mem::take(&mut gn.mesh) {
            match merged.iter_mut().find(|q| q.material == p.material) {
                Some(q) => {
                    let base = q.positions.len() as u32;
                    if !p.uvs.is_empty() || !q.uvs.is_empty() {
                        q.uvs.resize(q.positions.len(), [0.0; 2]);
                        let mut u = p.uvs;
                        u.resize(p.positions.len(), [0.0; 2]);
                        q.uvs.extend(u);
                    }
                    q.positions.extend(p.positions);
                    q.normals.extend(p.normals);
                    q.indices.extend(p.indices.iter().map(|i| i + base));
                }
                None => merged.push(p),
            }
        }
        gn.mesh = merged;
    }
    // Drawn cylinder barrels and rods: at their body's origin, as the kit's examples.
    let mut barrel_name: HashMap<String, (String, String)> = HashMap::new();
    for (name, ni, body) in &drawn_cyl {
        let node = &scene.nodes[*ni];
        let mut by_mat: BTreeMap<usize, Prim> = BTreeMap::new();
        let rot = Quat::from_mat4(&world[*ni]);
        // The rod's inner end, moved further into the barrel when the game's
        // stroke is longer than the model's.
        let (end, longer) = m
            .cylinders
            .iter()
            .find(|c| node.name.strip_suffix("_rod") == Some(c.name.as_str()))
            .and_then(|c| {
                let more = crate::cyl::for_game(scene, m, c)?.rod_longer;
                let tip = crate::cyl::rod_inner_end(scene, &c.name)?;
                Some(((tip - 0.5 * c.radius) as f32, more as f32))
            })
            .unwrap_or((f32::MAX, 0.0));
        for (si, s) in node.surfaces.iter().enumerate() {
            let slot = slot_for(&mut doc, s.material);
            let prim = by_mat.entry(slot).or_insert_with(|| Prim {
                material: Some(slot),
                ..Default::default()
            });
            let base = prim.positions.len() as u32;
            if let Some(uv) = uv_of(*ni, si, s) {
                prim.uvs.extend(uv);
            }
            for (p, nrm) in s.mesh.positions.iter().zip(&s.mesh.normals) {
                let mut p = Vec3::from(*p);
                if p.x > end {
                    p.x += longer;
                }
                let w = world[*ni].transform_point3(p);
                prim.positions.push(to_file(w - pivot[*body]).to_array());
                prim.normals.push(
                    to_file(rot * Vec3::from(*nrm))
                        .normalize_or_zero()
                        .to_array(),
                );
            }
            prim.indices.extend(s.mesh.indices.iter().map(|i| i + base));
        }
        let mesh: Vec<Prim> = by_mat.into_values().collect();
        *tri_count.entry(name.clone()).or_default() +=
            mesh.iter().map(Prim::triangles).sum::<usize>();
        doc.add(GNode {
            name: name.clone(),
            parent: Some(gnode_of_body[*body]),
            mesh,
            ..Default::default()
        });
        let cyl = name.rsplit_once('_').unwrap().0.to_string();
        let e = barrel_name.entry(cyl).or_default();
        if name.ends_with("_Barrel") {
            e.0 = name.clone();
        } else {
            e.1 = name.clone();
        }
    }
    // A moving track's shoe and wheels: drawn bodies on the main body, each
    // modelled once about its own node, as the kit's example has them (the
    // game draws them at every place of their kind, on both sides).
    let mut drawn_track: Vec<(&str, String)> = Vec::new();
    if let Some(w) = &plan.wheels {
        let mut taken: Vec<String> = plan.bodies.iter().map(|b| b.name.clone()).collect();
        taken.extend(drawn_cyl.iter().map(|c| c.0.clone()));
        let mut fresh = |base: &str| {
            let mut name = base.to_string();
            let mut k = 2;
            while taken.contains(&name) {
                name = format!("{base}{k}");
                k += 1;
            }
            taken.push(name.clone());
            name
        };
        for (key, base, part) in [
            ("sprocket", "TrackSprocket", w.sprocket),
            ("idler", "TrackIdler", w.idler),
            ("rollers", "TrackRoller", w.roller),
        ] {
            let Some(ni) = part.and_then(|pi| node_named(&m.parts[pi].name)) else {
                continue;
            };
            let node = &scene.nodes[ni];
            let centre = world[ni].transform_point3(Vec3::ZERO);
            let rot = Quat::from_mat4(&world[ni]);
            let mut by_mat: BTreeMap<usize, Prim> = BTreeMap::new();
            for (si, s) in node.surfaces.iter().enumerate() {
                let slot = slot_for(&mut doc, s.material);
                let prim = by_mat.entry(slot).or_insert_with(|| Prim {
                    material: Some(slot),
                    ..Default::default()
                });
                let base = prim.positions.len() as u32;
                if let Some(uv) = uv_of(ni, si, s) {
                    prim.uvs.extend(uv);
                }
                for (p, nrm) in s.mesh.positions.iter().zip(&s.mesh.normals) {
                    let q = world[ni].transform_point3(Vec3::from(*p));
                    prim.positions.push(to_file(q - centre).to_array());
                    prim.normals.push(
                        to_file(rot * Vec3::from(*nrm))
                            .normalize_or_zero()
                            .to_array(),
                    );
                }
                prim.indices.extend(s.mesh.indices.iter().map(|i| i + base));
            }
            let mesh: Vec<Prim> = by_mat.into_values().collect();
            let name = fresh(base);
            *tri_count.entry(name.clone()).or_default() +=
                mesh.iter().map(Prim::triangles).sum::<usize>();
            doc.add(GNode {
                name: name.clone(),
                parent: Some(gnode_of_body[0]),
                mesh,
                ..Default::default()
            });
            drawn_track.push((key, name));
        }
        // The shoe, lying on the ground under the model's origin.
        let t0 = &m.tracks[0];
        let shoe_mat = scene
            .nodes
            .iter()
            .find(|n| matches!(n.joint, Joint::OnPath { .. }))
            .and_then(|n| n.surfaces.first())
            .map(|s| s.material);
        if let Some(mi) = shoe_mat {
            let link = crate::tracks::link(t0);
            let slot = slot_for(&mut doc, mi);
            let uvs = match (&atlas, takes_pictures(&scene.materials[mi])) {
                // Not baked: the sheet's first texel.
                (Some(a), true) => {
                    vec![[0.5 / a.size as f32, 0.5 / a.height as f32]; link.positions.len()]
                }
                _ => vec![],
            };
            let prim = Prim {
                positions: link
                    .positions
                    .iter()
                    .map(|p| to_file(Vec3::from(*p)).to_array())
                    .collect(),
                normals: link
                    .normals
                    .iter()
                    .map(|p| to_file(Vec3::from(*p)).to_array())
                    .collect(),
                indices: link.indices.clone(),
                material: Some(slot),
                uvs,
            };
            let name = fresh("TrackLink");
            *tri_count.entry(name.clone()).or_default() += prim.triangles();
            doc.add(GNode {
                name: name.clone(),
                parent: Some(gnode_of_body[0]),
                mesh: vec![prim],
                ..Default::default()
            });
            drawn_track.push(("link_mesh", name));
        }
    }
    // Collision.
    let mut hull_report = BTreeMap::new();
    for (bi, b) in plan.bodies.iter().enumerate() {
        if b.drawn {
            continue;
        }
        let pieces: Vec<Piece> = shells(&tris_of_body[bi])
            .into_iter()
            .map(|tris| Piece { tris })
            .collect();
        let (hulls, dropped) = body_hulls(&pieces);
        hull_report.insert(
            b.name.clone(),
            json!({ "shapes": hulls.len(), "small_left_out": dropped }),
        );
        for (k, h) in hulls.iter().enumerate() {
            doc.add(GNode {
                name: format!("UCX_{}_{:02}", b.name, k + 1),
                parent: Some(gnode_of_body[bi]),
                mesh: vec![Prim {
                    positions: h.points.iter().map(|p| p.as_vec3().to_array()).collect(),
                    normals: vec![],
                    indices: h.tris.iter().flat_map(|t| t.map(|i| i as u32)).collect(),
                    material: None,
                    uvs: vec![],
                }],
                ..Default::default()
            });
        }
    }
    let body_index = |name: &str| plan.bodies.iter().position(|b| b.name == name);
    let place =
        |doc: &mut Doc, name: &str, body: usize, world_pt: Vec3, rotation: Option<[f32; 4]>| {
            doc.add(GNode {
                name: name.to_string(),
                parent: Some(gnode_of_body[body]),
                translation: to_file(world_pt - pivot[body]).to_array(),
                rotation,
                ..Default::default()
            });
        };
    // Packs have no linkages: a pin worked through one turns only as far
    // as its cylinder reaches without it.
    let narrowed: HashMap<usize, (f32, f32)> = m
        .cylinders
        .iter()
        .filter_map(|c| crate::cyl::for_game(scene, m, c)?.limits)
        .map(|(d, lo, hi)| (d, (lo, hi)))
        .collect();
    // Pins.
    let mut pins = Map::new();
    for (bi, b) in plan.bodies.iter().enumerate() {
        let (Some(h), Some(parent)) = (b.hinge, b.parent) else {
            continue;
        };
        let Joint::Revolute {
            axis,
            min,
            max,
            default,
        } = scene.nodes[h].joint
        else {
            continue;
        };
        let (min, max) = match narrowed.get(&h) {
            Some(&(lo, hi)) => {
                notes.push(format!(
                    "PIN_{}: turns {:.0} to {:.0} degrees in the game (the model's {:.0} to {:.0} needs its linkage, which packs don't have; the links are drawn fixed)",
                    b.name,
                    lo.to_degrees(),
                    hi.to_degrees(),
                    min.to_degrees(),
                    max.to_degrees()
                ));
                (lo, hi)
            }
            None => (min, max),
        };
        let default = default.clamp(min, max);
        let a = Vec3::from(axis);
        let (letter, sign) = if a.y.abs() >= a.x.abs() && a.y.abs() >= a.z.abs() {
            ("y", a.y.signum())
        } else if a.z.abs() >= a.x.abs() {
            ("z", a.z.signum())
        } else {
            ("x", a.x.signum())
        };
        let pin = format!("PIN_{}", b.name);
        place(&mut doc, &pin, parent, pivot[bi], None);
        let (lo, hi, start) = (
            min.to_degrees() as f64 * sign as f64,
            max.to_degrees() as f64 * sign as f64,
            default.to_degrees() as f64 * sign as f64,
        );
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
        let mut v = json!({ "parent": plan.bodies[parent].name, "child": b.name, "axis": letter });
        let full = (hi - lo) >= 359.0;
        let r2 = |x: f64| (x * 100.0).round() / 100.0 + 0.0;
        if letter == "y" {
            // The game's + lifts the child's front; the Studio's is the other way.
            v["limits_deg"] = json!([r2(-hi), r2(-lo)]);
            v["start_deg"] = json!(r2(-start));
        } else if !full {
            v["limits_deg"] = json!([r2(lo), r2(hi)]);
            v["start_deg"] = json!(r2(start));
            notes.push(format!(
                "{pin}: an \"{letter}\" pin; check its turning direction in the game"
            ));
        }
        if let Some(mo) = spec.motors.get(&b.name) {
            v["motor"] = json!({ "lever": mo.lever, "deg_per_s": mo.deg_per_s, "torque_nm": mo.torque_nm, "flow_m3s": mo.flow_m3s });
        }
        pins.insert(pin, v);
    }
    // Cylinders.
    let mut cylinders = Map::new();
    for c in &m.cylinders {
        let n = node_name(&c.name);
        let (Some(fw), Some(tw)) = (part_world(&c.from), part_world(&c.to)) else {
            continue;
        };
        let a = fw.transform_point3(local(c.from_point));
        let b = tw.transform_point3(local(c.to_point));
        // An end on a linkage bar rides the body the bar reaches for.
        let Some(gc) = crate::cyl::for_game(scene, m, c) else {
            continue;
        };
        let (fb, tb) = (plan.of_node[gc.from].unwrap(), plan.of_node[gc.to].unwrap());
        place(&mut doc, &format!("CYL_{n}_A"), fb, a, None);
        place(&mut doc, &format!("CYL_{n}_B"), tb, b, None);
        let g = spec.cylinders.get(&c.name).cloned().unwrap_or_default();
        let (closed, stroke) = (gc.closed, gc.stroke);
        let bore = g.bore.or(c.bore).unwrap_or(c.radius * 1.6);
        let rod = g.rod.or(c.rod).unwrap_or(bore * 0.55);
        let mut v = json!({
            "from": format!("CYL_{n}_A"), "to": format!("CYL_{n}_B"),
            "bore": r3(bore), "rod": r3(rod), "closed": r3(closed), "stroke": r3(stroke), "count": 1,
            "lever": g.lever.clone().or(c.lever.clone()).unwrap_or_default(),
        });
        if let Some((barrel, rodm)) = barrel_name.get(&n) {
            if !barrel.is_empty() {
                v["barrel"] = json!(barrel);
            }
            if !rodm.is_empty() {
                v["rod_mesh"] = json!(rodm);
            }
        }
        if g.reverse {
            v["reverse"] = json!(true);
        }
        if let Some(p) = g.pair.as_ref().or(c.pair.as_ref()) {
            v["pair"] = json!(p);
        }
        cylinders.insert(n, v);
    }
    // Wheels.
    let mut wheels = Vec::new();
    let mut wheel_rows: Vec<(Vec3, f64, f64)> = Vec::new();
    let mut wheel_names: Vec<String> = Vec::new();
    for w in &spec.wheels {
        let (frame, c, drawn_body, radius, width) = match &w.part {
            Some(part) => {
                let Some(bi) = body_index(&node_name(part)) else {
                    continue;
                };
                let n = node_named(part).unwrap();
                let mut lo = Vec3::splat(f32::MAX);
                let mut hi = Vec3::splat(f32::MIN);
                for s in &scene.nodes[n].surfaces {
                    for p in &s.mesh.positions {
                        let q = world[n].transform_point3(Vec3::from(*p));
                        lo = lo.min(q);
                        hi = hi.max(q);
                    }
                }
                let radius = w
                    .radius
                    .unwrap_or(((hi.z - lo.z).max(hi.x - lo.x) * 0.5) as f64);
                let width = w.width.unwrap_or((hi.y - lo.y) as f64);
                (
                    plan.bodies[bi].parent.unwrap_or(0),
                    pivot[bi],
                    Some(plan.bodies[bi].name.clone()),
                    radius,
                    width,
                )
            }
            None => {
                let frame = w.frame.as_deref().and_then(body_index).unwrap_or(0);
                let p = local(w.point.unwrap_or_default());
                (
                    frame,
                    p,
                    None,
                    w.radius.unwrap_or(0.0),
                    w.width.unwrap_or(0.0),
                )
            }
        };
        let side = if c.y >= 0.0 { "L" } else { "R" };
        let mut name = match (&w.name, &drawn_body) {
            (Some(n), _) => format!("WHL_{}", node_name(n)),
            (None, Some(b)) => format!("WHL_{b}"),
            (None, None) => format!("WHL_{}{side}", node_name(&w.axle)),
        };
        let mut k = 2;
        while wheel_names.contains(&name) {
            name = format!("{}{k}", name.trim_end_matches(char::is_numeric));
            k += 1;
        }
        wheel_names.push(name.clone());
        place(&mut doc, &name, frame, c, None);
        if radius > 0.0 {
            wheel_rows.push((c, radius, width));
        }
        let mut v = json!({ "node": name, "axle": w.axle });
        if let Some(b) = &drawn_body {
            v["mesh"] = json!(b);
        }
        if w.steer {
            v["steer"] = json!(true);
        }
        if !w.driven.is_null() && w.driven != json!(false) {
            v["driven"] = w.driven.clone();
        }
        if let Some(f) = &w.frame {
            v["frame"] = json!(f);
        }
        if w.radius.is_some() {
            v["radius"] = json!(r3(radius));
        }
        if w.width.is_some() {
            v["width"] = json!(r3(width));
        }
        if w.duals {
            v["duals"] = json!(true);
        }
        if let Some(o) = w.oscillate_deg {
            v["oscillate_deg"] = json!(o);
        }
        wheels.push(v);
    }
    // Seat.
    let mut sheet_seat = None;
    if let Some(s) = &spec.seat {
        // On the body the cab is on (an excavator's house), so the view
        // turns with it: the one named, else the body of the seat or cab part.
        let cab_part = |words: &[&str]| {
            m.parts.iter().position(|p| {
                let name = p.name.to_lowercase();
                words
                    .iter()
                    .any(|w| name.contains(w) || p.details.iter().any(|d| d.kind.name() == *w))
            })
        };
        let b = match s.body.as_deref() {
            Some(name) => body_index(name).unwrap_or(0),
            None => cab_part(&["seat"])
                .or_else(|| cab_part(&["cab"]))
                .and_then(|pi| node_named(&m.parts[pi].name))
                .and_then(|n| plan.of_node[n])
                .filter(|b| !plan.bodies[*b].drawn)
                .unwrap_or(0),
        };
        if b != 0 && s.body.is_none() {
            notes.push(format!(
                "the seat, the cab view and the exit hang on {} (the body the seat is in), so the view turns with it",
                plan.bodies[b].name
            ));
        }
        place(&mut doc, "SEAT", b, local(s.point), None);
        place(&mut doc, "CAM_Cab", b, local(s.camera), None);
        let exit = if s.exit[1] >= s.point[1] {
            "EXIT_L"
        } else {
            "EXIT_R"
        };
        place(&mut doc, exit, b, local(s.exit), None);
        sheet_seat = Some(json!({ "node": "SEAT", "camera": "CAM_Cab", "exit": exit }));
    }
    // Lamps.
    let mut lamps = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for l in &spec.lamps {
        let b = l.body.as_deref().and_then(body_index).unwrap_or(0);
        let k = counts.entry(l.kind.clone()).or_default();
        *k += 1;
        let name = format!(
            "LAMP_{}",
            l.name.as_deref().map(node_name).unwrap_or_else(|| format!(
                "{}{}",
                node_name(&l.kind),
                k
            ))
        );
        let dir = l.aim.map(local).unwrap_or(Vec3::X);
        place(&mut doc, &name, b, local(l.point), aim(to_file(dir)));
        let mut v = json!({ "node": name, "kind": l.kind });
        if let Some(g) = &l.group {
            v["group"] = json!(g);
        }
        lamps.push(v);
    }
    // The game block's own places.
    for (name, p) in &spec.places {
        let b = p.body.as_deref().and_then(body_index).unwrap_or(0);
        place(&mut doc, name, b, local(p.point), None);
    }
    // Tracks.
    let mut machine: Map<String, Value> = spec.machine.clone();
    let mut tracks_top = None;
    if spec.kind == Kind::Tracked {
        if let Some(t) = crate::tracks::sheet_numbers(scene, m, &world, origin) {
            for (name, p) in &t.places {
                place(&mut doc, name, 0, *p, None);
            }
            let mut nums = t.numbers.clone();
            if let Some(user) = machine.get("tracks").and_then(|v| v.as_object()) {
                for (k, v) in user {
                    nums.insert(k.clone(), v.clone());
                }
            }
            machine.insert("tracks".into(), Value::Object(nums.clone()));
            let mut top = nums;
            top.remove("belly");
            top.insert("front".into(), json!(t.front));
            top.insert("rear".into(), json!(t.rear));
            if plan.wheels.is_some() {
                // What's drawn of them: one shoe, laid round by the game.
                for (key, name) in &drawn_track {
                    if *key == "link_mesh" {
                        top.insert("link_mesh".into(), json!(name));
                    } else {
                        top.insert((*key).into(), json!([name]));
                    }
                }
                let n = crate::tracks::link_count(&m.tracks[0]);
                if (12..=120).contains(&n) {
                    top.insert("link_count".into(), json!(n));
                } else {
                    notes.push(format!(
                        "{n} shoes a side; the game draws 12 to 120, so it works the number out from the pitch: use a longer or shorter shoe_pitch"
                    ));
                }
            } else {
                // The model's own belts: no plain shoe from the game on top.
                top.insert("default_shoe".into(), json!(false));
            }
            tracks_top = Some(Value::Object(top));
        }
    }
    if let Some(c) = spec.com {
        let p = local(c) - origin;
        machine.insert(
            "com".into(),
            json!([r3(p.x as f64), r3(p.y as f64), r3(p.z as f64)]),
        );
    }
    // A wheeled machine's sizes from its wheels, where not given.
    if !wheel_rows.is_empty() && spec.kind != Kind::Tracked {
        let mut add = |k: &str, v: f64, est: &mut Vec<String>| {
            if !machine.contains_key(k) {
                machine.insert(k.into(), json!(r3(v)));
                est.push(format!("machine.{k} (from the wheels)"));
            }
        };
        let mut est = Vec::new();
        let r = wheel_rows.iter().map(|w| w.1).fold(0.0, f64::max);
        let w = wheel_rows.iter().map(|w| w.2).fold(0.0, f64::max);
        let xs: Vec<f32> = wheel_rows.iter().map(|w| w.0.x).collect();
        let ys: Vec<f32> = wheel_rows.iter().map(|w| w.0.y).collect();
        add("wheel_radius", r, &mut est);
        add("tyre_width", w, &mut est);
        let span = |v: &[f32]| {
            (v.iter().cloned().fold(f32::MIN, f32::max)
                - v.iter().cloned().fold(f32::MAX, f32::min)) as f64
        };
        if span(&xs) > 0.1 {
            add("wheelbase", span(&xs), &mut est);
        }
        add("track", span(&ys), &mut est);
        notes.extend(est);
    }
    let total_mass: f64 = plan.bodies.iter().filter_map(|b| b.mass).sum();
    if matches!(spec.kind, Kind::Wheeled | Kind::Trailer) && !machine.contains_key("mass") {
        machine.insert("mass".into(), json!(total_mass.round()));
    }
    // The sheet.
    let mut bodies = Map::new();
    for b in &plan.bodies {
        let mut v = json!({ "parent": b.parent.map(|p| plan.bodies[p].name.clone()) });
        if b.drawn {
            v["drawn"] = json!(true);
        } else {
            v["mass_kg"] = json!(b.mass.unwrap_or(5.0).max(5.0));
        }
        bodies.insert(b.name.clone(), v);
    }
    for (name, _, body) in &drawn_cyl {
        bodies.insert(
            name.clone(),
            json!({ "parent": plan.bodies[*body].name, "drawn": true }),
        );
    }
    for (_, name) in &drawn_track {
        bodies.insert(
            name.clone(),
            json!({ "parent": plan.bodies[0].name, "drawn": true }),
        );
    }
    let mut sheet = Map::new();
    sheet.insert("sheet".into(), json!(1));
    sheet.insert("id".into(), json!(spec.id));
    sheet.insert("name".into(), json!(spec.name));
    sheet.insert("kind".into(), json!(spec.kind.as_str()));
    if let Some(s) = &spec.shelf {
        sheet.insert("shelf".into(), json!(s));
    }
    if let Some(p) = spec.price {
        sheet.insert("price".into(), json!(p));
    }
    if let Some(f) = spec.fuel_tank_l {
        sheet.insert("fuel_tank_l".into(), json!(f));
    }
    sheet.insert("mesh".into(), json!(format!("meshes/{}.glb", spec.id)));
    if let Some(c) = &spec.controls {
        sheet.insert("controls".into(), json!(c));
    }
    if spec.kind != Kind::Attachment {
        sheet.insert("machine".into(), Value::Object(machine));
    }
    if let Some(t) = tracks_top {
        sheet.insert("tracks".into(), t);
    }
    sheet.insert("bodies".into(), Value::Object(bodies));
    if !pins.is_empty() {
        sheet.insert("pins".into(), Value::Object(pins));
    }
    if !cylinders.is_empty() {
        sheet.insert("cylinders".into(), Value::Object(cylinders));
    }
    if let Some(p) = spec.system_pressure {
        sheet.insert("system_pressure".into(), json!(p));
    }
    if let Some(p) = spec.pump_flow {
        sheet.insert("pump_flow".into(), json!(p));
    }
    if spec.kind != Kind::Tracked || !wheels.is_empty() {
        sheet.insert("wheels".into(), json!(wheels));
    }
    if let Some(s) = sheet_seat {
        sheet.insert("seat".into(), s);
    }
    if !lamps.is_empty() {
        sheet.insert("lamps".into(), json!(lamps));
    }
    for (k, v) in &spec.sheet {
        sheet.insert(k.clone(), v.clone());
    }
    let mut textured_names: Vec<String> = Vec::new();
    if atlas.is_some() {
        for (i, sm) in scene.materials.iter().enumerate() {
            if takes_pictures(sm) && mat_slot.contains_key(&i) {
                let n = doc.materials[mat_slot[&i]].name.clone();
                if !textured_names.contains(&n) {
                    textured_names.push(n);
                }
            }
        }
        if textured_names.len() > 16 {
            notes.push(format!(
                "{} painted materials; the game textures the first 16 (merge similar paints)",
                textured_names.len()
            ));
            textured_names.truncate(16);
        }
        sheet.insert(
            "textures".into(),
            crate::textures::sheet_block(&textured_names),
        );
    }
    let sheet = Value::Object(sheet);
    // Files.
    let glb = doc.write("pack export");
    let manifest = json!({
        "format": 2,
        "id": pack_id(&spec.id),
        "name": truncate(&spec.name, 60),
        "version": 1,
        "types": ["machine"],
    });
    let zip = {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            // The same bytes every time: a fixed date, a fixed order.
            let o = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .last_modified_time(zip::DateTime::default())
                .unix_permissions(0o644);
            let mut put = |name: &str, bytes: &[u8]| -> std::io::Result<()> {
                z.start_file(name, o)?;
                z.write_all(bytes)
            };
            put(
                "manifest.json",
                serde_json::to_string_pretty(&manifest).unwrap().as_bytes(),
            )
            .unwrap();
            put(
                &format!("machines/{}.json", spec.id),
                serde_json::to_string_pretty(&sheet).unwrap().as_bytes(),
            )
            .unwrap();
            put(&format!("meshes/{}.glb", spec.id), &glb).unwrap();
            put("preview.png", &preview).unwrap();
            for (name, bytes) in atlas.iter().flat_map(|a| &a.files) {
                put(name, bytes).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    };
    let mut side = Vec::new();
    if let Some(shoe) = crate::tracks::shoe_glb(scene) {
        side.push(("track_shoe.glb".to_string(), shoe));
    }
    // Levels of detail beside the pack: same nodes and pivots.
    let full = crate::lod::visible(&doc).max(1);
    let mut lods = Vec::new();
    for (i, (ratio, err)) in crate::lod::LEVELS.iter().enumerate() {
        let d = crate::lod::level(&doc, *ratio, *err);
        let t = crate::lod::visible(&d);
        lods.push(json!({
            "file": format!("{}_lod{}.glb", spec.id, i + 1),
            "triangles": t,
            "percent": (t as f64 * 1000.0 / full as f64).round() / 10.0,
        }));
        side.push((
            format!("{}_lod{}.glb", spec.id, i + 1),
            d.write("pack export"),
        ));
    }
    // Materials per body (the game keeps 16; 8 or fewer draws best).
    let mut mats_per_body: BTreeMap<String, usize> = BTreeMap::new();
    for n in &doc.nodes {
        if n.name.starts_with("UCX_") || n.mesh.is_empty() {
            continue;
        }
        let mut s: Vec<usize> = n.mesh.iter().filter_map(|p| p.material).collect();
        s.sort();
        s.dedup();
        mats_per_body.insert(n.name.clone(), s.len());
    }
    for (b, k) in &mats_per_body {
        if *k > 8 {
            notes.push(format!(
                "{b} uses {k} materials: 8 or fewer draws faster (merge similar ones)"
            ));
        }
    }
    let total = crate::lod::visible(&doc);
    if total > 250_000 {
        notes.push(format!(
            "{total} triangles: aim for 150,000 to 250,000 (the limit is 300,000)"
        ));
    }
    let report = json!({
        "id": spec.id,
        "triangles": crate::lod::visible(&doc),
        "collision_triangles": doc.triangles() - crate::lod::visible(&doc),
        "triangles_per_body": tri_count,
        "triangle_budget": "aim 150,000-250,000; limit 300,000",
        "lods": lods,
        "materials_per_body": mats_per_body,
        "bodies": plan.bodies.len() + drawn_cyl.len() + drawn_track.len(),
        "drawn_tracks": drawn_track.iter().map(|(k, n)| (k.to_string(), json!(n))).collect::<Map<String, Value>>(),
        "merged": plan.merged,
        "materials": doc.materials.iter().map(|m| m.name.clone()).collect::<Vec<_>>(),
        "collision": hull_report,
        "estimated": spec.estimated,
        "static_tracks": spec.static_tracks,
        "pictures": match &atlas {
            Some(a) => json!({ "sheet_px": [a.size, a.height], "files": a.files.iter().map(|f| f.0.clone()).collect::<Vec<_>>(), "materials": textured_names }),
            None => json!("none: flat colours with clean material names (the game ages them)"),
        },
        "notes": notes,
    });
    Ok(Exported {
        zip,
        side,
        sheet,
        report,
    })
}

fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0 + 0.0
}

fn truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// The manifest's id: the machine's, with `_pack` where it fits.
pub fn pack_id(id: &str) -> String {
    if id.len() + 5 <= 40 {
        format!("{id}_pack")
    } else {
        id.to_string()
    }
}

/// A plain grey PNG (a stand-in preview when no render is at hand).
pub fn grey_png(size: u32) -> Vec<u8> {
    let crc = |data: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        !c
    };
    let chunk = |out: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc(&body).to_be_bytes());
    };
    let row: Vec<u8> = std::iter::once(0u8)
        .chain([0x5au8, 0x5e, 0x62].repeat(size as usize))
        .collect();
    let raw: Vec<u8> = row.repeat(size as usize);
    // zlib with stored (uncompressed) blocks.
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65535).enumerate() {
        let last = (i + 1) * 65535 >= raw.len();
        z.push(last as u8);
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&size.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// The files inside a pack's zip, unpacked.
pub fn files(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read;
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(zip)) else {
        return vec![];
    };
    (0..z.len())
        .filter_map(|i| {
            let mut f = z.by_index(i).ok()?;
            let mut b = Vec::new();
            f.read_to_end(&mut b).ok()?;
            Some((f.name().to_string(), b))
        })
        .collect()
}

/// Words that must never be in a pack or its side folder (the real
/// machine's make and model, downloaded libraries, web addresses), and
/// where each was found.
pub fn scan(files: &[(String, Vec<u8>)], banned: &[String]) -> Vec<String> {
    let mut words: Vec<String> = banned
        .iter()
        .map(|b| b.to_lowercase())
        .filter(|b| b.len() >= 2)
        .collect();
    words.extend(["ambientcg", "polyhaven", "poly haven", "http"].map(String::from));
    let mut out = Vec::new();
    for (name, bytes) in files {
        let text = String::from_utf8_lossy(bytes).to_lowercase();
        for w in &words {
            if text.contains(w.as_str()) || name.to_lowercase().contains(w.as_str()) {
                out.push(format!("`{w}` is in {name}"));
            }
        }
        // Makers' names, whatever the project was told: as whole words in
        // file names and in everything written as text (names of parts,
        // bodies and materials, the sheet, the notes).
        let mut written = name.to_lowercase();
        written.push(' ');
        written.push_str(&readable(name, bytes));
        let mut found: Vec<&str> = written
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| MAKERS.binary_search(w).is_ok())
            .collect();
        found.sort_unstable();
        found.dedup();
        for w in found {
            out.push(format!("the maker's name `{w}` is in {name}"));
        }
    }
    out
}

/// Makers of machines, trucks and trailers, lower case and sorted. Only
/// names that are not also ordinary words for a part (no "case", "ram",
/// "man", "bell").
pub const MAKERS: &[&str] = &[
    "bobcat",
    "cat",
    "caterpillar",
    "chevrolet",
    "daf",
    "deere",
    "develon",
    "dodge",
    "doosan",
    "freightliner",
    "gehl",
    "gmc",
    "hino",
    "hitachi",
    "hyundai",
    "isuzu",
    "iveco",
    "jcb",
    "kato",
    "kenworth",
    "kobelco",
    "komatsu",
    "kubota",
    "liebherr",
    "liugong",
    "mack",
    "manitou",
    "mercedes",
    "navistar",
    "neuson",
    "peterbilt",
    "sany",
    "scania",
    "sumitomo",
    "takeuchi",
    "tatra",
    "terex",
    "volvo",
    "wacker",
    "xcmg",
    "yanmar",
    "zoomlion",
];

/// The part of a file a person or the game reads as text: all of a text
/// file, the JSON chunk of a GLB, nothing of a picture.
fn readable(name: &str, bytes: &[u8]) -> String {
    let low = name.to_lowercase();
    if low.ends_with(".glb") {
        let len = bytes
            .get(12..16)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .unwrap_or(0);
        return bytes
            .get(20..20 + len)
            .map(|j| String::from_utf8_lossy(j).to_lowercase())
            .unwrap_or_default();
    }
    if [".json", ".md", ".txt", ".csv", ".gltf"]
        .iter()
        .any(|e| low.ends_with(e))
    {
        return String::from_utf8_lossy(bytes).to_lowercase();
    }
    String::new()
}

#[cfg(test)]
mod maker_tests {
    use super::*;

    #[test]
    fn makers_are_sorted_and_found_as_whole_words() {
        let mut sorted = MAKERS.to_vec();
        sorted.sort_unstable();
        assert_eq!(sorted, MAKERS, "keep MAKERS sorted: it is searched");
        let hit = |name: &str, text: &str| scan(&[(name.into(), text.as_bytes().to_vec())], &[]);
        assert_eq!(hit("machine.json", r#"{"name":"Komatsu_boom"}"#).len(), 1);
        assert_eq!(hit("cat_320.json", "{}").len(), 1);
        // Ordinary words that only contain one.
        assert!(hit(
            "machine.json",
            r#"{"name":"catwalk","note":"category, mackerel"}"#
        )
        .is_empty());
        // Bytes of a picture are not text.
        assert!(hit("preview.png", "komatsu").is_empty());
    }
}
