//! Health rules for identities: expired external login, missing services and
//! intercept patterns of one identity that cover names of another.

use std::collections::BTreeSet;
use std::ops::Bound;

use serde::Serialize;

use super::model::Identity;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Health {
    Ok,
    Disabled,
    ExtLoginExpired,
    MfaNeeded,
    NoServices,
}

/// Classify one identity. An expired external login wins over a missing
/// service list, because it explains the missing services.
pub fn identity_health(identity: &Identity) -> Health {
    if !identity.active {
        Health::Disabled
    } else if identity.needs_ext_auth {
        Health::ExtLoginExpired
    } else if identity.mfa_needed {
        Health::MfaNeeded
    } else if identity.services.is_empty() {
        Health::NoServices
    } else {
        Health::Ok
    }
}

/// Host names that two identities intercept with the same priority, sorted
/// and without duplicates. `pattern` is a wildcard of `pattern_identity` that
/// covers wildcards of `covered_identity`, or empty when both identities list
/// the same exact names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    pub pattern: String,
    pub pattern_identity: String,
    pub pattern_identifier: String,
    pub covered_identity: String,
    pub covered_identifier: String,
    pub covered_names: Vec<String>,
}

/// Upper bound of distinct host names read per identity, counted separately
/// for wildcards and exact names, so one status refresh stays cheap. An
/// identity above the bound is reported by `overlap_check_incomplete`.
pub const MAX_NAMES_PER_IDENTITY: usize = 2048;

/// List the intercepts of two active identities that the tunneler cannot
/// tell apart. The tunneler ranks an exact host name above any wildcard, so a
/// wildcard that covers an exact name of another identity is no conflict.
/// Two cases remain: a wildcard that covers a wildcard of another identity
/// (equal wildcards included), one entry per wildcard and identity pair, and
/// exact names listed by both identities, one entry per identity pair. Names
/// compare without case and are returned in lower case.
pub fn intercept_overlaps(identities: &[Identity]) -> Vec<Overlap> {
    let active: Vec<(&Identity, BTreeSet<String>)> = identities
        .iter()
        .filter(|i| i.active)
        .map(|i| (i, reversed_names(i)))
        .collect();
    let mut overlaps = Vec::new();
    for (owner, owner_names) in &active {
        let patterns = owner_names
            .iter()
            .map(|r| unreverse(r))
            .filter(|h| h.starts_with("*."));
        for pattern in patterns {
            let key: String = pattern[1..].chars().rev().collect();
            for (other, other_names) in active
                .iter()
                .filter(|(o, _)| o.identifier != owner.identifier)
            {
                let mut names: Vec<String> = other_names
                    .range::<str, _>((Bound::Included(key.as_str()), Bound::Unbounded))
                    .take_while(|r| r.starts_with(&key))
                    .map(|r| unreverse(r))
                    .filter(|n| n.starts_with("*.") && covers(&pattern, n))
                    .collect();
                if !names.is_empty() {
                    names.sort();
                    overlaps.push(Overlap {
                        pattern: pattern.clone(),
                        pattern_identity: owner.name.clone(),
                        pattern_identifier: owner.identifier.clone(),
                        covered_identity: other.name.clone(),
                        covered_identifier: other.identifier.clone(),
                        covered_names: names,
                    });
                }
            }
        }
    }
    for (index, (owner, owner_names)) in active.iter().enumerate() {
        for (other, other_names) in active.iter().skip(index + 1) {
            if other.identifier == owner.identifier {
                continue;
            }
            let mut names: Vec<String> = owner_names
                .intersection(other_names)
                .map(|r| unreverse(r))
                .filter(|n| !n.starts_with("*."))
                .collect();
            if !names.is_empty() {
                names.sort();
                overlaps.push(Overlap {
                    pattern: String::new(),
                    pattern_identity: owner.name.clone(),
                    pattern_identifier: owner.identifier.clone(),
                    covered_identity: other.name.clone(),
                    covered_identifier: other.identifier.clone(),
                    covered_names: names,
                });
            }
        }
    }
    overlaps
}

/// Collect the lower-case host names of one identity, each reversed so that
/// a domain suffix becomes a prefix range of the sorted set.
fn reversed_names(identity: &Identity) -> BTreeSet<String> {
    let (wildcards, exact) = split_names(identity);
    wildcards
        .into_iter()
        .take(MAX_NAMES_PER_IDENTITY)
        .chain(exact.into_iter().take(MAX_NAMES_PER_IDENTITY))
        .collect()
}

/// Split the reversed lower-case host names into wildcards and exact names.
fn split_names(identity: &Identity) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut wildcards = BTreeSet::new();
    let mut exact = BTreeSet::new();
    for host in host_names(identity) {
        let host = host.to_ascii_lowercase();
        let reversed: String = host.chars().rev().collect();
        if host.starts_with("*.") {
            wildcards.insert(reversed);
        } else {
            exact.insert(reversed);
        }
    }
    (wildcards, exact)
}

/// List the identifiers of active identities with more wildcards or exact
/// names than `MAX_NAMES_PER_IDENTITY`; the overlap check for them is
/// incomplete and the window says so.
pub fn overlap_check_incomplete(identities: &[Identity]) -> Vec<String> {
    identities
        .iter()
        .filter(|i| i.active)
        .filter(|i| {
            let (wildcards, exact) = split_names(i);
            wildcards.len() > MAX_NAMES_PER_IDENTITY || exact.len() > MAX_NAMES_PER_IDENTITY
        })
        .map(|i| i.identifier.clone())
        .collect()
}

fn host_names(identity: &Identity) -> impl Iterator<Item = &str> {
    identity
        .services
        .iter()
        .flat_map(|s| s.addresses.iter())
        .filter_map(|a| a.host_name.as_deref())
}

fn unreverse(reversed: &str) -> String {
    reversed.chars().rev().collect()
}

/// Return true when `pattern` (`*.domain` or an exact name) matches `name`.
/// A wildcard name matches when its own domain lies inside the pattern domain.
fn covers(pattern: &str, name: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    match pattern.strip_prefix('*') {
        Some(suffix) => {
            name.trim_start_matches('*').ends_with(&suffix) && name.len() > suffix.len()
        }
        None => pattern == name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::model::{Address, Service};

    fn identity(name: &str, hosts: &[&str]) -> Identity {
        Identity {
            name: name.into(),
            identifier: format!("/ids/{name}.json"),
            active: true,
            loaded: true,
            services: hosts
                .iter()
                .map(|h| Service {
                    name: format!("svc-{h}"),
                    addresses: vec![Address {
                        host_name: Some((*h).into()),
                        ip: None,
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn healthy_identity_is_ok() {
        assert_eq!(
            identity_health(&identity("a", &["git.example"])),
            Health::Ok
        );
    }

    #[test]
    fn expired_login_wins_over_missing_services() {
        let mut id = identity("a", &[]);
        id.needs_ext_auth = true;
        assert_eq!(identity_health(&id), Health::ExtLoginExpired);
    }

    #[test]
    fn active_identity_without_services_is_flagged() {
        assert_eq!(identity_health(&identity("a", &[])), Health::NoServices);
    }

    #[test]
    fn disabled_identity_is_not_flagged_for_services() {
        let mut id = identity("a", &[]);
        id.active = false;
        assert_eq!(identity_health(&id), Health::Disabled);
    }

    #[test]
    fn mfa_needed_is_flagged() {
        let mut id = identity("a", &["x.example"]);
        id.mfa_needed = true;
        assert_eq!(identity_health(&id), Health::MfaNeeded);
    }

    #[test]
    fn covers_matches_subdomains_only() {
        assert!(covers("*.corp.example", "git.int.corp.example"));
        assert!(covers("*.corp.example", "*.int.corp.example"));
        assert!(!covers("*.corp.example", "corp.example"));
        assert!(!covers("*.corp.example", "evilcorp.example"));
        assert!(covers("Git.Example", "git.example"));
        assert!(!covers("git.example", "*.example"));
    }

    #[test]
    fn exact_name_under_a_wildcard_of_another_identity_is_no_overlap() {
        // The tunneler ranks an exact host name above a wildcard.
        let ids = vec![
            identity("old", &["*.corp.example"]),
            identity("new", &["git.int.corp.example"]),
        ];
        assert!(intercept_overlaps(&ids).is_empty());
    }

    #[test]
    fn equal_exact_names_in_two_identities_overlap_once() {
        let ids = vec![
            identity("a", &["git.example", "b.example"]),
            identity("b", &["Git.Example", "c.example"]),
        ];
        assert_eq!(
            intercept_overlaps(&ids),
            vec![Overlap {
                pattern: String::new(),
                pattern_identity: "a".into(),
                pattern_identifier: "/ids/a.json".into(),
                covered_identity: "b".into(),
                covered_identifier: "/ids/b.json".into(),
                covered_names: vec!["git.example".into()],
            }]
        );
    }

    #[test]
    fn reports_wildcard_of_one_identity_covering_a_wildcard_of_another() {
        let ids = vec![
            identity("old", &["*.corp.example"]),
            identity("new", &["*.int.corp.example"]),
        ];
        assert_eq!(
            intercept_overlaps(&ids),
            vec![Overlap {
                pattern: "*.corp.example".into(),
                pattern_identity: "old".into(),
                pattern_identifier: "/ids/old.json".into(),
                covered_identity: "new".into(),
                covered_identifier: "/ids/new.json".into(),
                covered_names: vec!["*.int.corp.example".into()],
            }]
        );
    }

    #[test]
    fn overlaps_are_grouped_per_identity_pair_without_duplicates() {
        let ids = vec![
            identity("old", &["*.example"]),
            identity("new", &["*.b.example", "*.a.example", "*.b.example"]),
        ];
        let overlaps = intercept_overlaps(&ids);
        assert_eq!(overlaps.len(), 1);
        assert_eq!(
            overlaps[0].covered_names,
            vec!["*.a.example", "*.b.example"]
        );
    }

    #[test]
    fn identities_with_equal_names_get_separate_overlaps() {
        let mut second = identity("ops", &["*.gitea.example"]);
        second.identifier = "/ids/other-ops.json".into();
        let ids = vec![
            identity("old", &["*.example"]),
            identity("ops", &["*.git.example"]),
            second,
        ];
        let overlaps = intercept_overlaps(&ids);
        let covered: Vec<&str> = overlaps
            .iter()
            .map(|o| o.covered_identifier.as_str())
            .collect();
        assert_eq!(covered, vec!["/ids/ops.json", "/ids/other-ops.json"]);
    }

    #[test]
    fn names_compare_without_case() {
        let ids = vec![
            identity("old", &["*.Example"]),
            identity("new", &["*.Git.EXAMPLE"]),
        ];
        let overlaps = intercept_overlaps(&ids);
        assert_eq!(overlaps[0].pattern, "*.example");
        assert_eq!(overlaps[0].covered_names, vec!["*.git.example"]);
    }

    #[test]
    fn many_names_are_capped_per_identity() {
        let hosts: Vec<String> = (0..20_000).map(|n| format!("*.h{n}.example")).collect();
        let refs: Vec<&str> = hosts.iter().map(String::as_str).collect();
        let ids = vec![identity("old", &["*.example"]), identity("new", &refs)];
        let start = std::time::Instant::now();
        let overlaps = intercept_overlaps(&ids);
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        assert_eq!(overlaps[0].covered_names.len(), MAX_NAMES_PER_IDENTITY);
        assert_eq!(overlap_check_incomplete(&ids), vec!["/ids/new.json"]);
    }

    #[test]
    fn many_exact_names_cannot_push_out_a_wildcard() {
        let mut hosts: Vec<String> = (0..5_000).map(|n| format!("a{n}.other")).collect();
        hosts.push("*.zzz.example".into());
        let refs: Vec<&str> = hosts.iter().map(String::as_str).collect();
        let ids = vec![
            identity("wide", &refs),
            identity("new", &["*.git.zzz.example"]),
        ];
        assert_eq!(intercept_overlaps(&ids)[0].pattern, "*.zzz.example");
    }

    #[test]
    fn equal_wildcards_in_two_identities_overlap() {
        let ids = vec![identity("a", &["*.example"]), identity("b", &["*.example"])];
        assert_eq!(intercept_overlaps(&ids).len(), 2);
    }

    #[test]
    fn ignores_overlaps_inside_one_identity_and_from_disabled_ones() {
        let mut old = identity("old", &["*.example"]);
        old.active = false;
        let ids = vec![old, identity("new", &["*.example", "*.a.example"])];
        assert!(intercept_overlaps(&ids).is_empty());
    }

    #[test]
    fn no_overlap_when_covered_identity_lists_no_services() {
        // The covered name is known only while the identity lists services,
        // so an identity without services yields no overlap entry.
        let ids = vec![identity("old", &["*.example"]), identity("new", &[])];
        assert!(intercept_overlaps(&ids).is_empty());
    }
}
