//! Lockfile hygiene pins — regression guard for the 2026-12 `serde 1.0.229`
//! yanked-release failure of the scheduled `security` workflow.
//!
//! `cargo audit --deny warnings` and `cargo deny` (`yanked = "deny"`) fail
//! when a locked release is yanked from crates.io. Those tools need the
//! network, so this offline test pins the known-bad versions and the
//! serde-family lockstep so a bad `cargo update`/revert is caught by
//! `cargo test` before CI's audit job.

use std::collections::BTreeMap;

/// Releases known to be yanked from crates.io. Add entries as they appear.
const YANKED: &[(&str, &str)] = &[
    ("serde", "1.0.229"),
    ("serde_core", "1.0.229"),
    ("serde_derive", "1.0.229"),
];

/// name -> every locked version of that package.
fn locked_packages() -> BTreeMap<String, Vec<String>> {
    let lock = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock"))
        .expect("Cargo.lock must be readable");
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut name: Option<String> = None;
    for line in lock.lines() {
        if let Some(n) = line
            .strip_prefix("name = \"")
            .and_then(|s| s.strip_suffix('"'))
        {
            name = Some(n.to_string());
        } else if let Some(v) = line
            .strip_prefix("version = \"")
            .and_then(|s| s.strip_suffix('"'))
        {
            if let Some(n) = name.take() {
                out.entry(n).or_default().push(v.to_string());
            }
        }
    }
    out
}

#[test]
fn lockfile_contains_no_known_yanked_release() {
    let pkgs = locked_packages();
    for (name, bad) in YANKED {
        let versions = pkgs.get(*name).cloned().unwrap_or_default();
        assert!(
            !versions.iter().any(|v| v == bad),
            "Cargo.lock pins {name} {bad}, which is yanked from crates.io; \
             run `cargo update -p {name}` (see CHANGELOG / RUSTSEC gate)"
        );
    }
}

#[test]
fn serde_family_is_locked_in_lockstep() {
    // serde re-exports serde_core/serde_derive at the same version; a skew
    // means a partial update and risks a yanked or mismatched pair.
    let pkgs = locked_packages();
    let one = |n: &str| -> String {
        let v = pkgs
            .get(n)
            .unwrap_or_else(|| panic!("{n} missing from Cargo.lock"));
        assert_eq!(v.len(), 1, "{n} locked at multiple versions: {v:?}");
        v[0].clone()
    };
    let serde = one("serde");
    assert_eq!(serde, one("serde_core"), "serde / serde_core version skew");
    assert_eq!(
        serde,
        one("serde_derive"),
        "serde / serde_derive version skew"
    );
}

#[test]
fn guard_detects_the_bad_version() {
    // Self-check: the known-bad entry is really in the denylist, so the
    // guard above cannot silently pass because the list was emptied.
    assert!(YANKED.contains(&("serde", "1.0.229")));
}
