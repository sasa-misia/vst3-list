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

/// `/dev/full` is a disk without room.
#[cfg(target_os = "linux")]
#[test]
fn an_output_that_cannot_be_written_is_an_error() {
    let (plugins, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_vst3-list"))
            .args(arguments)
            .arg("--folder")
            .arg(plugins.path())
            .stdout(std::fs::File::create("/dev/full").unwrap())
            .status()
            .unwrap()
    };
    assert!(!run(&["inventory", "--json"]).success());
    assert!(!run(&["--out", out.path().to_str().unwrap()]).success());
    assert!(out.path().join("VST3_List.xlsx").is_file());
}

#[test]
fn a_folder_that_cannot_be_read_is_not_called_empty() {
    let (folder, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = |plugins: &std::path::Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_vst3-list"))
            .arg("--folder")
            .arg(plugins)
            .arg("--out")
            .arg(out.path())
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let hint = "in another folder?";
    assert!(run(folder.path()).contains(hint));
    assert!(!run(&folder.path().join("missing")).contains(hint));
}

#[test]
fn a_name_cannot_rewrite_the_screen() {
    let (package, plugins) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let manifest = format!(
        r#"{{ "version": 1, "system": "{}", "vendors": [], "files": [], "registry": [], "not_copied": [],
            "libraries": [ {{ "name": "a\u001b[2Jb\nWritten", "from": "/x" }} ] }}"#,
        std::env::consts::OS
    );
    std::fs::write(package.path().join("manifest.json"), manifest).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_vst3-list"))
        .args(["restore", "--from"])
        .arg(package.path())
        .arg("--folder")
        .arg(plugins.path())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success() && !text.contains('\u{1b}'), "{text}");
    assert!(!text.lines().any(|line| line.trim_start().starts_with("Written")), "{text}");
}
