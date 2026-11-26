//! The licence of the project (MIT OR Apache-2.0) is stated wherever a tool or a reader looks for it.

use std::fs;
use std::path::Path;

const LICENCE: &str = "MIT OR Apache-2.0";

#[test]
fn every_package_states_the_licence_of_the_project() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read =
        |path: &str| fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"));

    assert!(read("Cargo.toml").contains(&format!("license = \"{LICENCE}\"")));
    assert!(read("ui/src-tauri/Cargo.toml").contains(&format!("license = \"{LICENCE}\"")));
    assert!(read("ui/package.json").contains(&format!("\"license\": \"{LICENCE}\"")));

    let mut crates = 0;
    for entry in fs::read_dir(root.join("crates")).unwrap() {
        let manifest = entry.unwrap().path().join("Cargo.toml");
        let text = fs::read_to_string(&manifest).unwrap();
        assert!(
            text.contains("license.workspace = true"),
            "{} states no licence",
            manifest.display()
        );
        crates += 1;
    }
    assert!(crates >= 8, "only {crates} crates were found");

    assert!(read("LICENSE-MIT").starts_with("MIT License"));
    assert!(
        read("LICENSE-APACHE").contains("Apache License")
            && read("LICENSE-APACHE").contains("Version 2.0")
    );
}
