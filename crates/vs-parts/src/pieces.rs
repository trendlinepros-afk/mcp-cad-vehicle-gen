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
        _ => return None,
    };
    let rot = crate::custom::euler_quat(d.rotation_deg);
    let at = Vec3::from(d.position.map(|v| v as f32));
    r.node = node;
    r.origin = (rot * Vec3::from(r.origin) + at).into();
    r.along = (rot * Vec3::from(r.along)).into();
    r.up = (rot * Vec3::from(r.up)).into();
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
