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

/// The large pieces' settings, in words.
pub fn pieces_doc() -> String {
    [
        crate::pieces_under::DOC,
        crate::pieces_body::DOC,
        crate::pieces_arm::DOC,
    ]
    .join("\n\n")
}
