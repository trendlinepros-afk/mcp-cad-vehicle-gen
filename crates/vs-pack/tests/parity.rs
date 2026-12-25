//! The Studio's pack checker gives the verdicts of the game's own
//! (`tools/check_pack.py` of modding kit 10, game 0.5.14): PASS or FAIL,
//! and each error, warning and note in the same words.
//!
//! The expected lines here were printed by `python3 -I check_pack.py`
//! on the same bytes (set `VS_PACK_DUMP` to a folder to write each pack
//! there and run it again). With the kit on the machine (`VS_MODDING_KIT`,
//! or where this repo's development keeps it) and python3, every example
//! pack is put through both.

use std::io::{Cursor, Read, Write};

use serde_json::{json, Value};

const FIXTURE: &[u8] = include_bytes!("fixtures/example_excavator.zip");

fn dump(tag: &str, bytes: &[u8]) {
    if let Ok(dir) = std::env::var("VS_PACK_DUMP") {
        std::fs::write(format!("{dir}/{tag}.zip"), bytes).unwrap();
    }
}

/// The kit's example excavator with its sheet and manifest changed.
fn edited(tag: &str, sheet: impl Fn(&mut Value), manifest: impl Fn(&mut Value)) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.ends_with("machines/example_excavator.json") {
            let mut v: Value = serde_json::from_slice(&data).unwrap();
            sheet(&mut v);
            data = serde_json::to_vec_pretty(&v).unwrap();
        } else if name.ends_with("manifest.json") {
            let mut v: Value = serde_json::from_slice(&data).unwrap();
            manifest(&mut v);
            data = serde_json::to_vec_pretty(&v).unwrap();
        }
        out.start_file(name, opts).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    dump(tag, &bytes);
    bytes
}

fn errors(bytes: &[u8]) -> Vec<String> {
    let r = vs_pack::check::check_zip(bytes);
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    r.errors
}

const W: &str = "machines/example_excavator.json";

#[test]
fn the_kit_10_example_passes_as_in_python() {
    let r = vs_pack::check::check_zip(FIXTURE);
    assert_eq!(
        r.as_python("example_excavator.zip"),
        "example_excavator: 21 bodies, 1,508 triangles, 0 wheels, 52 nodes\nexample_excavator.zip: PASS\n"
    );
}

/// "Drawn tracks" (0.5.11): the shoe, its count and pitch, and the wheels.
#[test]
fn drawn_tracks_are_checked_as_in_python() {
    let track = |key: &'static str, v: Value| {
        errors(&edited(
            &format!("track_{key}"),
            |s| s["tracks"][key] = v.clone(),
            |_| {},
        ))
    };
    assert_eq!(
        track("link_mesh", json!("Turret")),
        [format!("{W} tracks: \"link_mesh\" must name a body marked \"drawn\": true with a \"parent\" (\"Turret\")")]
    );
    assert_eq!(
        track("link_mesh", json!(5)),
        [format!("{W} tracks: \"link_mesh\" must name a body marked \"drawn\": true with a \"parent\" (\"5\")")]
    );
    for bad in [json!(5), json!(20.5), json!("40"), json!(true), json!(121)] {
        assert_eq!(
            track("link_count", bad),
            [format!(
                "{W} tracks: \"link_count\" is a whole number of links a side, 12 to 120"
            )]
        );
    }
    for good in [json!(12), json!(40.0), json!(120)] {
        assert!(track("link_count", good).is_empty());
    }
    assert_eq!(
        track("default_shoe", json!("no")),
        [format!("{W} tracks: \"default_shoe\" is true or false")]
    );
    assert!(track("default_shoe", json!(false)).is_empty());
    assert_eq!(
        track("pitch", json!(5)),
        [format!(
            "{W} tracks: \"pitch\" is 5; it must be from 0.02 to 1"
        )]
    );
    assert_eq!(
        track("sprocket", json!([])),
        [format!(
            "{W} tracks: \"sprocket\" is a list of bodies marked \"drawn\""
        )]
    );
    assert_eq!(
        track("idler", json!(["Chassis"])),
        [format!("{W} tracks: \"idler\" must name a body marked \"drawn\": true with a \"parent\" (\"Chassis\")")]
    );
    assert_eq!(
        track("rollers", json!(["Track_Roller", "Nope", 3, null])),
        ["Nope", "3", "None"].map(|b| format!(
            "{W} tracks: \"rollers\" must name a body marked \"drawn\": true with a \"parent\" (\"{b}\")"
        ))
    );
}

/// A shoe may have 600 triangles: it's drawn up to 240 times.
#[test]
fn a_heavy_shoe_is_refused_as_in_python() {
    // The model's biggest mesh as the shoe, and again on two lugs under it;
    // collision under it doesn't count.
    let mut want = 0;
    let mut z = zip::ZipArchive::new(Cursor::new(FIXTURE)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let name = f.name().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        if name.ends_with(".glb") {
            let jl = u32::from_le_bytes(data[12..16].try_into().unwrap()) as usize;
            let mut g: Value = serde_json::from_slice(&data[20..20 + jl]).unwrap();
            let tris = |g: &Value, m: usize| -> u64 {
                g["meshes"][m]["primitives"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        let k = p.get("indices").unwrap_or(&p["attributes"]["POSITION"]);
                        g["accessors"][k.as_u64().unwrap() as usize]["count"]
                            .as_u64()
                            .unwrap()
                            / 3
                    })
                    .sum()
            };
            let big = (0..g["meshes"].as_array().unwrap().len())
                .max_by_key(|m| tris(&g, *m))
                .unwrap();
            want = 3 * tris(&g, big);
            let nodes = g["nodes"].as_array_mut().unwrap();
            let link = nodes
                .iter()
                .position(|n| n["name"] == "Track_Link")
                .unwrap();
            let n = nodes.len();
            nodes[link]["mesh"] = json!(big);
            nodes[link]["children"] = json!([n, n + 1, n + 2]);
            nodes.push(json!({ "name": "Lug", "mesh": big }));
            nodes.push(json!({ "name": "Pad", "mesh": big }));
            nodes.push(json!({ "name": "UCX_Lug_01", "mesh": big }));
            let mut j = serde_json::to_vec(&g).unwrap();
            while !j.len().is_multiple_of(4) {
                j.push(b' ');
            }
            let rest = data[20 + jl..].to_vec();
            let mut glb = b"glTF".to_vec();
            glb.extend(2u32.to_le_bytes());
            glb.extend(((20 + j.len() + rest.len()) as u32).to_le_bytes());
            glb.extend((j.len() as u32).to_le_bytes());
            glb.extend(0x4E4F_534Au32.to_le_bytes());
            glb.extend(j);
            glb.extend(rest);
            data = glb;
        }
        out.start_file(name, opts).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    dump("heavy_shoe", &bytes);
    assert!(want > 600, "{want}");
    assert_eq!(
        errors(&bytes),
        [format!("{W} tracks: the link \"Track_Link\" has {want} triangles (at most 600: it's drawn up to 240 times): use fewer")]
    );
}

/// A pack's and a machine's name: nothing that reads like the dealer's own
/// words (prices, "on sale (", square brackets, invisible characters).
#[test]
fn names_are_checked_as_in_python() {
    let cases: &[(&str, Option<&str>)] = &[
        (
            "Digger $500",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "Digger \u{ff04}5",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "normally 5",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "Dig 20 bucks",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "EUR 5 digger",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "5 \u{20ac} off",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "price 5usd",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        (
            "\u{ff11}\u{ff12} dollars",
            Some("has a price in it: take it out (prices are set on zirtola.com)"),
        ),
        ("5 usdollar", None),
        (
            "Digger [red]",
            Some("has square brackets in it: take them out, or use round ones"),
        ),
        (
            "Digger on sale (now)",
            Some("has \"on sale (\" in it: take it out (the dealer writes sales itself)"),
        ),
        (
            "\u{ff2f}\u{ff2e} \u{ff33}\u{ff21}\u{ff2c}\u{ff25} (x",
            Some("has \"on sale (\" in it: take it out (the dealer writes sales itself)"),
        ),
        (
            "On  Sale (",
            Some("has \"on sale (\" in it: take it out (the dealer writes sales itself)"),
        ),
        (
            "Digger\u{200b} One",
            Some(
                "has control, invisible or direction characters in it: type it again in plain text",
            ),
        ),
        (
            "Digger\u{2028}x",
            Some(
                "has control, invisible or direction characters in it: type it again in plain text",
            ),
        ),
        (
            "x\ty",
            Some("has control or direction characters in it: type it again in plain text"),
        ),
        ("Fine Name (v2)", None),
    ];
    for (i, (name, why)) in cases.iter().enumerate() {
        let sheet = errors(&edited(
            &format!("name{i}"),
            |s| s["name"] = json!(name),
            |_| {},
        ));
        let pack = errors(&edited(
            &format!("mname{i}"),
            |_| {},
            |m| m["name"] = json!(name),
        ));
        match why {
            Some(why) => {
                assert_eq!(sheet, [format!("{W}: \"name\" {why}")], "{name:?}");
                assert_eq!(
                    pack,
                    [format!(
                        "manifest \"name\" {why} (the game takes 1 to 60 characters)"
                    )],
                    "{name:?}"
                );
            }
            None => assert!(
                sheet.is_empty() && pack.is_empty(),
                "{name:?}: {sheet:?} {pack:?}"
            ),
        }
    }
    // A machine's name is 60 characters at most now, as a pack's.
    let long = "A".repeat(61);
    assert_eq!(
        errors(&edited("name_long", |s| s["name"] = json!(long), |_| {})),
        [format!(
            "{W}: \"name\" is 61 characters (60 at most): shorten it"
        )]
    );
}

/// A dump bed works on tracks from 0.5.11: it is checked, not waved off.
#[test]
fn a_bed_on_a_tracked_machine_is_checked() {
    let e = errors(&edited(
        "tracked_bed",
        |s| s["bed"] = json!({ "node": "BED_Floor", "length": 2, "width": 1.5, "height": 0.5 }),
        |_| {},
    ));
    assert_eq!(
        e,
        [format!("{W} bed: \"node\" must name a BED_ node in the .glb (the middle of the floor's tail edge)")]
    );
    let e = errors(&edited("kind_boat", |s| s["kind"] = json!("boat"), |_| {}));
    assert_eq!(
        e[0],
        format!("{W}: \"kind\" must be \"wheeled\", \"tracked\", \"trailer\", \"attachment\" or \"equipment\"")
    );
}

/// A look for the game's own 3 in trash pump's strainer: one box, in the
/// file's axes (x left... the game's forward is the file's z).
fn equipment(tag: &str, scale: f32, sheet: impl Fn(&mut Value)) -> Vec<u8> {
    use vs_pack::glb::{Doc, GNode, Prim};
    let mut doc = Doc::default();
    let (lo, hi) = ([-0.08f32, -0.08, -0.04], [0.08f32, 0.08, 0.33]);
    let mut positions = Vec::new();
    for k in 0..8 {
        positions.push([0, 1, 2].map(|a| scale * if k >> a & 1 == 1 { hi[a] } else { lo[a] }));
    }
    let indices = vec![
        0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4, 6,
        1, 3, 5, 3, 7, 5,
    ];
    let normals = positions
        .iter()
        .map(|p| glam::Vec3::from(*p).normalize().to_array())
        .collect();
    doc.add(GNode {
        name: "Strainer".into(),
        mesh: vec![Prim {
            positions,
            normals,
            indices,
            material: None,
            uvs: vec![],
        }],
        ..Default::default()
    });
    let mut s = json!({ "sheet": 1, "id": "plain_strainer", "name": "Plain Strainer", "kind": "equipment",
        "base": "pump3", "mesh": "meshes/plain_strainer.glb", "parts": { "Strainer": {} } });
    sheet(&mut s);
    let manifest = json!({ "format": 2, "id": "plain_strainer", "name": "Plain Strainer", "version": 1, "types": ["machine"] });
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in [
        (
            "manifest.json",
            serde_json::to_vec_pretty(&manifest).unwrap(),
        ),
        (
            "machines/plain_strainer.json",
            serde_json::to_vec_pretty(&s).unwrap(),
        ),
        ("meshes/plain_strainer.glb", doc.write("test")),
        ("preview.png", vs_pack::export::grey_png(64)),
    ] {
        out.start_file(name, opts).unwrap();
        out.write_all(&data).unwrap();
    }
    let bytes = out.finish().unwrap().into_inner();
    dump(tag, &bytes);
    bytes
}

/// The new pack kind, `"kind": "equipment"` (a look for the game's own
/// pumps and generator): checked as the game does, part by part.
#[test]
fn equipment_looks_are_checked_as_in_python() {
    let w = "machines/plain_strainer.json";
    let r = vs_pack::check::check_zip(&equipment("eq_ok", 1.0, |_| {}));
    assert_eq!(r.as_python("p.zip"), "p.zip: PASS\n");
    let r = vs_pack::check::check_zip(&equipment("eq_big", 3.0, |_| {}));
    assert_eq!(
        r.errors,
        [
            (65, "forward"),
            (16, "left"),
            (16, "right"),
            (16, "down"),
            (16, "up")
        ]
        .map(|(cm, way)| format!(
            "{w} part Strainer: it stands out {cm} cm further {way} than ours (at most 8): make it smaller there (what you bump into stays the game's)"
        ))
    );
    let r = vs_pack::check::check_zip(&equipment("eq_small", 0.1, |_| {}));
    assert_eq!(
        r.errors,
        [format!("{w} part Strainer: it's 0.04 m at its longest and ours is 0.38 m so it may not be in metres: fix the scale (in Blender, Ctrl+A > Scale) and export again")]
    );
    let r = vs_pack::check::check_zip(&equipment("eq_base", 1.0, |s| s["base"] = json!("dz20")));
    assert_eq!(
        r.errors,
        [format!("{w}: \"base\" must be the game's own thing this look is for: pump6 (6 in trailer pump), pump10 (10 in trailer pump), pump3 (3 in trash pump), genset (45 kVA generator set)")]
    );
    let r = vs_pack::check::check_zip(&equipment("eq_part", 1.0, |s| {
        s["parts"] = json!({ "Strainer": {}, "Nozzle": {}, "Body": { "node": "Frame" } });
        s["machine"] = json!({});
    }));
    assert_eq!(
        r.errors,
        [
            format!("{w} part Body: no node \"Frame\" in meshes/plain_strainer.glb: use the object's name from the .glb (Blender's outliner)"),
            format!("{w} part Nozzle: the 3 in trash pump has no part of that name (its parts: Body, SuctionHose, Layflat, Strainer): use one of those"),
        ]
    );
    assert_eq!(
        r.warnings,
        [format!("{w}: \"machine\" is ignored: equipment changes the look only, how it works stays the game's")]
    );
}

/// With the kit and python3 here: every example pack through both.
#[test]
fn every_kit_example_gets_the_python_verdict() {
    let kit = std::env::var("VS_MODDING_KIT").unwrap_or_else(|_| {
        "/tmp/claude-0/-home-user-mcp-cad-vehicle-gen/56019962-3f2c-50fd-bd75-d28f811200d6/scratchpad/round2/vehicle-studio-round-2/modding-kit".into()
    });
    let tool = format!("{kit}/tools/check_pack.py");
    let Ok(dir) = std::fs::read_dir(format!("{kit}/examples/packs")) else {
        println!("note: no modding kit at {kit}; skipped");
        return;
    };
    let mut packs: Vec<std::path::PathBuf> = dir
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "zip"))
        .collect();
    packs.sort();
    // (and the packs VS_PACK_DUMP holds, if any: the edited ones above)
    if let Ok(more) = std::env::var("VS_PACK_PARITY") {
        packs.extend(
            std::fs::read_dir(more)
                .unwrap()
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|e| e == "zip")),
        );
    }
    let mut ran = 0;
    for p in &packs {
        let path = p.to_str().unwrap();
        let Ok(py) = std::process::Command::new("python3")
            .args(["-I", &tool, path])
            .output()
        else {
            println!("note: no python3; skipped");
            return;
        };
        let sorted = |s: &str| {
            let mut l: Vec<String> = s.lines().map(str::to_owned).collect();
            l.sort();
            l
        };
        let ours = vs_pack::check::check_zip(&std::fs::read(p).unwrap()).as_python(path);
        assert_eq!(
            sorted(&ours),
            sorted(&String::from_utf8_lossy(&py.stdout)),
            "{path}"
        );
        ran += 1;
    }
    assert!(ran >= 17, "{ran} example packs");
    println!("{ran} packs: the same verdicts as check_pack.py");
}
