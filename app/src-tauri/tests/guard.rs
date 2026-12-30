//! The guard of `adr-012`: a build of the app with its default features does not hold the code
//! that reads keys from `.env` or the environment.

use std::process::Command;

/// The packages `ecta-app` is built from, as `cargo tree` lists them.
fn packages(features: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO"))
        .args(["tree", "--package", "ecta-app", "--edges", "normal,build"])
        .args(["--prefix", "none", "--locked", "--offline"])
        .args(features)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("UTF-8")
        .lines()
        .filter_map(|line| line.split(' ').next())
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_app_depends_on_the_environment_source_only_with_dev_env() {
    let built = packages(&[]);
    assert!(built.iter().any(|name| name == "ecta-keys-windows"));
    assert!(!built.iter().any(|name| name == "ecta-dev-env"));
    // The same question finds it when it is there, so the assertion above can fail.
    let with_feature = packages(&["--features", "dev-env"]);
    assert!(with_feature.iter().any(|name| name == "ecta-dev-env"));
}
