//! The large ready-made pieces together: their connection points and
//! their settings in words.

use glam::Vec3;

use crate::generators::{Detail, PartDetail};

/// The points other parts connect to on a large piece (pins, lugs,
/// mounts), in the frame of the part the piece is in: the piece's own
/// anchors turned and moved by its rotation_deg and position.
pub fn anchors(d: &PartDetail) -> Option<Vec<(&'static str, [f64; 3])>> {
    let own = match &d.kind {
        Detail::TrackFrame(p) => p.anchors(),
        Detail::Carbody(p) => p.anchors(),
        Detail::LeafAxle(p) => p.anchors(),
        Detail::TrailerCoupler(p) => p.anchors(),
        Detail::WaterPump(p) => p.anchors(),
        Detail::Sluice(p) => p.anchors(),
        Detail::Trommel(p) => p.anchors(),
        Detail::WashHopper(p) => p.anchors(),
        Detail::WashFrame(p) => p.anchors(),
        Detail::HaulBody(p) => p.anchors(),
        Detail::HaulerFrame(p) => p.anchors(),
        Detail::HaulerTractor(p) => p.anchors(),
        Detail::LoaderBucket(p) => p.anchors(),
        Detail::LoaderLink(p) => p.anchors(),
        Detail::Bellcrank(p) => p.anchors(),
        Detail::LoaderArms(p) => p.anchors(),
        Detail::LoaderRear(p) => p.anchors(),
        Detail::LoaderFront(p) => p.anchors(),
        Detail::PushBlade(p) => p.anchors(),
        Detail::PushArms(p) => p.anchors(),
        Detail::DozerHull(p) => p.anchors(),
        k => crate::pieces_body::anchors(k).or_else(|| crate::pieces_arm::anchors(k))?,
    };
    let rot = crate::custom::euler_quat(d.rotation_deg);
    let at = Vec3::new(
        d.position[0] as f32,
        d.position[1] as f32,
        d.position[2] as f32,
    );
    Some(
        own.into_iter()
            .map(|(n, p)| {
                let q = rot * Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) + at;
                (n, [q.x as f64, q.y as f64, q.z as f64])
            })
            .collect(),
    )
}

/// Where this piece works the ground or carries a load.
pub fn rub(d: &PartDetail, node: usize) -> Option<vs_scene::Rub> {
    let mut r = match &d.kind {
        Detail::Bucket(p) => p.rub(),
        Detail::DozerBlade(p) => p.rub(),
        Detail::PushBlade(p) => p.rub(),
        Detail::DumpBody(p) => p.rub(),
        Detail::LoaderBucket(p) => p.rub(),
        Detail::HaulBody(p) => p.rub(),
        Detail::WashHopper(p) => p.rub(),
        _ => return None,
    };
    let rot = crate::custom::euler_quat(d.rotation_deg);
    let at = Vec3::from(d.position.map(|v| v as f32));
    r.node = node;
    r.origin = (rot * Vec3::from(r.origin) + at).into();
    r.along = (rot * Vec3::from(r.along)).into();
    r.up = (rot * Vec3::from(r.up)).into();
    if let Some((c, _)) = &mut r.hollow {
        *c = (rot * Vec3::from(*c) + at).into();
    }
    if let Some([a, b]) = r.bed {
        // Turned by quarter turns the box stays a box.
        let (a, b) = (rot * Vec3::from(a) + at, rot * Vec3::from(b) + at);
        r.bed = Some([a.min(b).into(), a.max(b).into()]);
    }
    Some(r)
}

/// The large pieces' settings, in words.
pub fn pieces_doc() -> String {
    [
        crate::pieces_under::DOC,
        crate::pieces_body::DOC,
        crate::pieces_arm::DOC,
        crate::pieces_haul::DOC,
        crate::pieces_wash::DOC,
        crate::pieces_adt::DOC,
        crate::pieces_loader::DOC,
        crate::pieces_dozer::DOC,
    ]
    .join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::expand;

    /// The dozer, loader, hauler and wash plant pieces: (settings, most
    /// triangles). The defaults, then odd sizes that must still build.
    const PIECES: &[(&str, usize)] = &[
        (r#"{"kind":"dozer_hull"}"#, 72_000),
        (r#"{"kind":"push_arms"}"#, 17_500),
        (r#"{"kind":"push_blade"}"#, 24_000),
        (
            r#"{"kind":"push_blade","width":2.4,"wing":0.3,"wing_deg":0,"spill_guard":0,"arm_spacing":2.0}"#,
            24_000,
        ),
        (r#"{"kind":"loader_front"}"#, 45_000),
        (
            r#"{"kind":"loader_front","fenders":false,"lamps":false}"#,
            45_000,
        ),
        (r#"{"kind":"loader_rear"}"#, 74_000),
        (
            r#"{"kind":"loader_rear","fenders":false,"hood_drop":0.0}"#,
            74_000,
        ),
        (r#"{"kind":"loader_arms"}"#, 20_000),
        (r#"{"kind":"bellcrank"}"#, 6_000),
        (r#"{"kind":"loader_link"}"#, 4_000),
        (r#"{"kind":"loader_bucket"}"#, 10_000),
        (r#"{"kind":"loader_bucket","width":2.4,"teeth":8}"#, 14_000),
        (r#"{"kind":"hauler_tractor"}"#, 70_000),
        (r#"{"kind":"hauler_tractor","fenders":false}"#, 70_000),
        (r#"{"kind":"hauler_frame"}"#, 74_000),
        (r#"{"kind":"haul_body"}"#, 26_000),
        (
            r#"{"kind":"haul_body","width":3.2,"front":5.0,"height":1.8,"tail_rise":0.9,"ribs":8}"#,
            26_000,
        ),
        (r#"{"kind":"wash_frame"}"#, 82_000),
        (
            r#"{"kind":"wash_frame","walkway":false,"chute":false,"tilt_deg":3}"#,
            82_000,
        ),
        (r#"{"kind":"wash_hopper"}"#, 16_000),
        (
            r#"{"kind":"wash_hopper","bars":16,"grizzly_tilt_deg":0}"#,
            20_000,
        ),
        (r#"{"kind":"trommel"}"#, 61_000),
        (
            r#"{"kind":"trommel","diameter":0.6,"length":1.8,"rings":0.75,"screen":[-0.2,0.8],"mouth":0.45,"lifters":0}"#,
            60_000,
        ),
        (r#"{"kind":"sluice"}"#, 36_000),
        (
            r#"{"kind":"sluice","length":1.5,"width":0.45,"riffles":8,"head_z":0.6}"#,
            36_000,
        ),
        (r#"{"kind":"water_pump"}"#, 19_000),
        (r#"{"kind":"water_pump","size":0.5}"#, 19_000),
    ];

    fn detail(json: &str) -> Detail {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    #[test]
    fn machine_pieces_build_within_their_budget_and_roles() {
        let mut bad = Vec::new();
        for (json, most) in PIECES {
            let d = detail(json);
            let parts = match expand(&d) {
                Ok(p) => p,
                Err(e) => {
                    bad.push(format!("{json}: {e}"));
                    continue;
                }
            };
            let n: usize = parts.iter().map(|(_, m)| m.indices.len() / 3).sum();
            if n < 200 || n > *most {
                bad.push(format!("{json}: {n} triangles, at most {most}"));
            }
            for (role, m) in &parts {
                if !d.roles().contains(&role.as_str()) {
                    bad.push(format!("{json}: role {role} is not listed"));
                }
                if !m
                    .positions
                    .iter()
                    .chain(&m.normals)
                    .flatten()
                    .all(|v| v.is_finite())
                {
                    bad.push(format!("{json}: {role} has a bad vertex or normal"));
                }
                if m.positions.len() != m.normals.len() {
                    bad.push(format!("{json}: {role} misses normals"));
                }
            }
            let doc = pieces_doc();
            if !doc.contains(&format!("- {}:", d.name())) {
                bad.push(format!("{}: no entry in the guide", d.name()));
            }
            let one = PartDetail {
                kind: d,
                position: [0.0; 3],
                rotation_deg: [0.0; 3],
                ..serde_json::from_str(json).unwrap()
            };
            if anchors(&one).is_none_or(|a| a.is_empty()) {
                bad.push(format!("{json}: no anchors"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn machine_pieces_refuse_sizes_that_cannot_work() {
        for json in [
            r#"{"kind":"trommel","pitch":0.02,"hole":0.01}"#,
            r#"{"kind":"trommel","rings":1.3}"#,
            r#"{"kind":"sluice","riffles":60}"#,
            r#"{"kind":"sluice","head_z":0.2}"#,
            r#"{"kind":"wash_frame","axis":[0.0,1.0]}"#,
            r#"{"kind":"wash_hopper","rise":0.3}"#,
            r#"{"kind":"haul_body","tail_rise":2.0}"#,
            r#"{"kind":"hauler_frame","axles":[-2.75,-3.5]}"#,
            r#"{"kind":"hauler_tractor","nose":1.0}"#,
            r#"{"kind":"water_pump","size":9}"#,
        ] {
            assert!(expand(&detail(json)).is_err(), "{json} should be refused");
        }
    }

    #[test]
    fn buckets_blades_and_beds_say_where_they_wear() {
        for json in [
            r#"{"kind":"loader_bucket"}"#,
            r#"{"kind":"push_blade"}"#,
            r#"{"kind":"haul_body"}"#,
        ] {
            let d: PartDetail = serde_json::from_str(json).unwrap();
            assert!(rub(&d, 0).is_some(), "{json}");
        }
    }
}
