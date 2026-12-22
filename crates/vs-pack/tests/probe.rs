//! Acceptance step 2: the probe machine from the hand-off, exported with
//! the pack exporter, agrees with the reference pack on node positions,
//! pin limits and body names.

use std::io::Read;

use serde_json::Value;
use vs_kernel::preview::PreviewKernel;
use vs_pack::{export, GameSpec};
use vs_parts::Machine;

fn glb_json(glb: &[u8]) -> Value {
    vs_pack::glb::read(glb).unwrap().0
}

fn file(zip: &[u8], name: &str) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).unwrap();
    let mut f = z.by_name(name).unwrap();
    let mut out = Vec::new();
    f.read_to_end(&mut out).unwrap();
    out
}

/// Node name -> (parent name, translation).
fn nodes(j: &Value) -> Vec<(String, Option<String>, [f64; 3])> {
    let ns = j["nodes"].as_array().unwrap();
    let mut parent = vec![None; ns.len()];
    for (i, n) in ns.iter().enumerate() {
        for c in n["children"].as_array().into_iter().flatten() {
            parent[c.as_u64().unwrap() as usize] = Some(i);
        }
    }
    ns.iter()
        .enumerate()
        .map(|(i, n)| {
            let t = n["translation"].as_array().map(|a| {
                [
                    a[0].as_f64().unwrap(),
                    a[1].as_f64().unwrap(),
                    a[2].as_f64().unwrap(),
                ]
            });
            (
                n["name"].as_str().unwrap().to_string(),
                parent[i].map(|p| ns[p]["name"].as_str().unwrap().to_string()),
                t.unwrap_or([0.0; 3]),
            )
        })
        .collect()
}

pub fn probe_spec() -> GameSpec {
    serde_json::from_str(
        r#"{
          "id": "studio_probe", "name": "Studio Export Probe", "kind": "wheeled", "controls": "pickup",
          "bodies": { "Frame": { "mass_kg": 1500, "parts": ["Frame"] }, "Arm": { "mass_kg": 120 } },
          "machine": { "mass": 1620, "wheel_radius": 0.3, "tyre_width": 0.2, "wheelbase": 1.4, "track": 1.3 },
          "com": [0.0, 0.0, 0.5],
          "wheels": [
            { "point": [0.7, 0.65, 0.3], "axle": "front", "steer": true, "driven": true },
            { "point": [0.7, -0.65, 0.3], "axle": "front", "steer": true, "driven": true },
            { "point": [-0.7, 0.65, 0.3], "axle": "rear", "driven": true },
            { "point": [-0.7, -0.65, 0.3], "axle": "rear", "driven": true }
          ],
          "seat": { "point": [-0.3, 0.0, 0.9], "camera": [-0.3, 0.0, 1.5], "exit": [-0.3, 1.4, 0.0] },
          "estimated": ["bodies", "wheels", "seat"]
        }"#,
    )
    .unwrap()
}

#[test]
fn the_probe_converts_as_the_reference_does() {
    let machine: Machine =
        serde_json::from_str(include_str!("fixtures/probe_machine.json")).unwrap();
    let Machine::Custom { params: m } = machine else {
        panic!("custom")
    };
    let scene = vs_parts::custom::build(&mut PreviewKernel::new(), &m).unwrap();
    let out = export(&scene, &m, &probe_spec(), vec![]).unwrap_or_else(|e| panic!("{e}"));
    let reference = include_bytes!("fixtures/probe_pack.zip");
    let ours = glb_json(&file(&out.zip, "meshes/studio_probe.glb"));
    let theirs = glb_json(&file(reference, "meshes/studio_probe.glb"));
    let (a, b) = (nodes(&ours), nodes(&theirs));
    // Every reference node is there, on the same parent, at the same place.
    for (name, parent, t) in &b {
        let Some((_, p, u)) = a.iter().find(|(n, ..)| n == name) else {
            panic!(
                "missing node {name}; ours: {:?}",
                a.iter().map(|x| &x.0).collect::<Vec<_>>()
            )
        };
        assert_eq!(p, parent, "{name}'s parent");
        if !name.starts_with("UCX_") {
            for k in 0..3 {
                assert!(
                    (u[k] - t[k]).abs() < 1e-3,
                    "{name}: ours {u:?}, reference {t:?}"
                );
            }
        }
    }
    // Same bodies and pin limits.
    let sheet: Value =
        serde_json::from_slice(&file(&out.zip, "machines/studio_probe.json")).unwrap();
    let ref_sheet: Value =
        serde_json::from_slice(&file(reference, "machines/studio_probe.json")).unwrap();
    let keys = |v: &Value| {
        let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(keys(&sheet["bodies"]), keys(&ref_sheet["bodies"]));
    assert_eq!(
        sheet["pins"]["PIN_Arm"]["limits_deg"],
        ref_sheet["pins"]["PIN_Arm"]["limits_deg"]
    );
    assert_eq!(sheet["pins"]["PIN_Arm"]["axis"], "y");
    assert_eq!(sheet["machine"]["com"], ref_sheet["machine"]["com"]);
    // Clean material names, and the vertices turned onto the file's axes:
    // the frame (2 m long in the Studio's X) is 2 m long along the file's Z.
    let mats: Vec<&str> = ours["materials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert!(
        mats.contains(&"Paint") && mats.contains(&"CabGlass"),
        "{mats:?}"
    );
    let frame = &ours["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "Frame")
        .unwrap();
    let acc = &ours["accessors"][ours["meshes"][frame["mesh"].as_u64().unwrap() as usize]
        ["primitives"][0]["attributes"]["POSITION"]
        .as_u64()
        .unwrap() as usize];
    let len_z = acc["max"][2].as_f64().unwrap() - acc["min"][2].as_f64().unwrap();
    assert!(len_z > 1.9 && len_z < 2.2, "{len_z}");
}
