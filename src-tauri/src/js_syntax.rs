//! Parses generated page scripts with Node, because string checks cannot tell that a script is
//! valid JavaScript: one stray brace stops the whole script on every page. Skipped when Node is not
//! installed.

use std::process::Command;

pub fn assert_parses(name: &str, script: &str) {
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join(format!("{name}.js"));
    std::fs::write(&file, script).expect("write script");
    match Command::new("node").arg("--check").arg(&file).output() {
        Ok(output) => assert!(
            output.status.success(),
            "{name} is not valid JavaScript: {}",
            String::from_utf8_lossy(&output.stderr)
        ),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("node not found: skipped the syntax check of {name}");
        }
        Err(error) => panic!("could not run node: {error}"),
    }
}
