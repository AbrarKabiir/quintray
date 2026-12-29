use std::process::Command;

#[test]
fn it_says_which_version_it_is() {
    let out = Command::new(env!("CARGO_BIN_EXE_quintray"))
        .arg("--version")
        .output()
        .expect("quintray starts");
    assert!(out.status.success());
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(said.trim(), "quintray 0.1.0");
}
