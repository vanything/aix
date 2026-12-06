#![cfg(target_os = "macos")]

use std::process::Command;

use aix_sandbox::{Sandbox, SandboxProfile, SeatbeltSandbox};

#[test]
fn blocks_reads_outside_workspace() {
    let workspace = tempfile::tempdir().unwrap();
    let outside = tempfile::Builder::new()
        .prefix("aix-outside")
        .tempdir_in(std::env::current_dir().unwrap())
        .unwrap();
    std::fs::write(workspace.path().join("inside.txt"), "inside").unwrap();
    std::fs::write(outside.path().join("secret.txt"), "secret").unwrap();

    let sandbox = SeatbeltSandbox::new(SandboxProfile::default(), workspace.path().to_path_buf());
    if !sandbox.available() {
        eprintln!("skipping: sandbox-exec is not available");
        return;
    }

    let mut inside = Command::new("cat");
    inside.arg(workspace.path().join("inside.txt"));
    sandbox.apply(&mut inside).unwrap();
    assert!(inside.status().unwrap().success());

    let mut blocked = Command::new("cat");
    blocked.arg(outside.path().join("secret.txt"));
    sandbox.apply(&mut blocked).unwrap();
    assert!(!blocked.status().unwrap().success());
}
