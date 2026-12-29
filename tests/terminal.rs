//! The terminal program as the user starts it.
use std::process::{Command, Stdio};

#[test]
fn a_reader_that_stops_early_does_not_stop_the_list() {
    let (plugins, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut program = Command::new(env!("CARGO_BIN_EXE_vst3-list"))
        .arg("--folder")
        .arg(plugins.path())
        .arg("--out")
        .arg(out.path())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // as in `vst3-list | head -n 1`
    drop(program.stdout.take());
    assert!(program.wait().unwrap().success());
    assert!(out.path().join("VST3_List.xlsx").is_file());
}
