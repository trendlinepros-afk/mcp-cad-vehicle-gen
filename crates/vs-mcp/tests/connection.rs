//! The connection test against the real server program.

use vs_mcp::connect::{self, Places, State};

#[test]
fn the_real_server_passes_the_connection_test() {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_vehicle-studio-mcp"));
    let root = std::env::temp_dir().join(format!("vs-connection-{}", std::process::id()));
    let checks = connect::test(Some(exe), &root, &Places::default());
    assert_eq!(checks[0].state, State::Ok, "{checks:?}");
    assert_eq!(checks[1].state, State::Ok, "{checks:?}");
    // No AI app is set up here: said, but not as a fault.
    assert!(checks[2..].iter().all(|c| c.state == State::Info));
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0, "left nothing");
    let _ = std::fs::remove_dir_all(root);
}
