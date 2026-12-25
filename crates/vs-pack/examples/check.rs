//! Check a pack's zip with the Studio's port of the game's checker, printing
//! what the kit's `tools/check_pack.py` prints (warnings, notes, summary,
//! verdict, errors), for comparing the two line by line:
//! `cargo run --release -p vs-pack --example check -- pack.zip [more.zip]`.
fn main() {
    let mut rc = 0;
    for p in std::env::args().skip(1) {
        let bytes = std::fs::read(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
        let r = vs_pack::check::check_zip(&bytes);
        print!("{}", r.as_python(&p));
        rc |= i32::from(!r.pass());
    }
    std::process::exit(rc);
}
