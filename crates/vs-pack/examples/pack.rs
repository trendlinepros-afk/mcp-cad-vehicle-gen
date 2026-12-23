//! Export a saved machine and game block as a pack (for checking with the
//! kit's own checker): `cargo run -p vs-pack --example pack -- machine.json game.json out.zip`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[0]).unwrap();
    // A project's machine.json, or the bare part-by-part machine.
    let m = match serde_json::from_str::<vs_parts::Machine>(&text) {
        Ok(vs_parts::Machine::Custom { params }) => params,
        _ => serde_json::from_str::<vs_parts::custom::CustomMachine>(&text).unwrap(),
    };
    let spec: vs_pack::GameSpec =
        serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let scene = vs_parts::custom::build(&mut vs_kernel::preview::PreviewKernel::new(), &m).unwrap();
    match vs_pack::export(&scene, &m, &spec, vs_pack::export::grey_png(512)) {
        Ok(out) => {
            std::fs::write(&a[2], &out.zip).unwrap();
            let dir = std::path::Path::new(&a[2]).with_extension("side");
            std::fs::create_dir_all(&dir).unwrap();
            for (name, bytes) in &out.side {
                std::fs::write(dir.join(name), bytes).unwrap();
            }
            println!("{}", serde_json::to_string_pretty(&out.report).unwrap());
        }
        Err(e) => println!("{e}"),
    }
}
