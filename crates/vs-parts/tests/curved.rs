//! A bucket designed from scratch with curved shapes (bent wrapper plate,
//! smooth side plates, ears with pin bores, teeth) builds as closed,
//! smooth geometry and passes every hard build rule.

use vs_kernel::preview::PreviewKernel;
use vs_parts::custom::{build, CustomMachine};

#[test]
fn curved_bucket_builds_and_passes_the_rules() {
    let m: CustomMachine = serde_json::from_str(include_str!("fixtures/bucket.json")).unwrap();
    let s = build(&mut PreviewKernel::new(), &m).unwrap();
    s.validate().unwrap();
    let v = vs_scene::rules::check(&s, &Default::default());
    assert!(v.is_empty(), "{}", vs_scene::rules::report(&v));
    // Wrapper, two side plates, two ears, lip bar, five teeth.
    let pieces: usize = s.nodes[0]
        .surfaces
        .iter()
        .map(|x| x.mesh.indices.len())
        .sum();
    assert!(pieces > 30_000, "{pieces} indices");
}
