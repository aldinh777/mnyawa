use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
use tempfile::TempDir;
fn session(dir: &TempDir, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_mnyawa"))
        .env("MNYAWA_DATA_DIR", dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}
#[test]
fn first_run_import_reopen_duplicate_and_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let a = format!("0x{}", "ab".repeat(20));
    let out = session(&dir, "1\n2\nmonero\nxmr\n3\ninvalid\n\n");
    assert!(out.contains("Welcome") && out.contains("Invalid or unsupported"));
    assert!(!out.contains("Monero") && !out.contains("XMR") && !out.contains("Fetch USD price?"));
    assert_eq!(out.matches("Select one of the listed networks.").count(), 3);
    assert!(!dir.path().join("watch.json").exists());
    let out = session(&dir, &format!("1\n3\n{a}\ns\n"));
    assert!(out.contains("coins.llama.fi") && !out.contains("Save offline"));
    assert!(!dir.path().join("watch.json").exists());
    let mut profile = mnyawa_wallet::watch::Profile::open(dir.path()).unwrap();
    for slug in ["eth", "base"] {
        let n = mnyawa_chains::NETWORKS
            .iter()
            .find(|n| n.slug == slug)
            .unwrap();
        profile.import(n, a.clone()).unwrap();
    }
    drop(profile);
    let out = session(&dir, "\n");
    assert!(!out.contains("Welcome") && !out.contains(&a) && !out.contains("Fetching"));
    assert!(out.contains("Ethereum") && out.contains("Total Portfolio  Unavailable"));
    assert!(!out.contains("0xabab"));
    let out = session(&dir, &format!("i\neth\n{a}\ny\n"));
    assert!(out.contains("Already watching") && out.contains("2. Base"));
}
#[test]
fn delete_prompt_defaults_to_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = mnyawa_wallet::watch::Profile::open(dir.path()).unwrap();
    let near = mnyawa_chains::NETWORKS
        .iter()
        .find(|n| n.slug == "near")
        .unwrap();
    profile.import(near, "sample-fixture.near".into()).unwrap();
    drop(profile);
    let out = session(&dir, "d\n\n");
    assert!(out.contains("Delete account?") && !out.contains("Account deleted."));
    assert!(session(&dir, "d\ny\n").contains("Account deleted."));
    assert!(session(&dir, "").contains("Welcome"));
}
#[test]
fn unknown_profile_version_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("watch.json");
    let bytes = br#"{"version":99,"accounts":[]}"#;
    fs::write(&path, bytes).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mnyawa"))
        .env("MNYAWA_DATA_DIR", dir.path())
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(fs::read(path).unwrap(), bytes);
}
#[test]
fn rejects_unexpected_input_without_echoing_it() {
    let output = Command::new(env!("CARGO_BIN_EXE_mnyawa"))
        .arg("unused-sample")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        !String::from_utf8(output.stderr)
            .unwrap()
            .contains("unused-sample")
    );
}
