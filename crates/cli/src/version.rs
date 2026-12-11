//! Choose which registry release matches the user's gpui dependency.

use semver::Version;

use crate::project::GpuiDep;
use crate::schema::{Release, Releases};

#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Matched(Release),
    Untested { release: Release, warning: String },
    NoMatch { nearest: Option<Release> },
}

/// A release whose `version` and `gpui` both parsed as semver.
struct Parsed<'a> {
    release: &'a Release,
    version: Version,
    gpui: Version,
}

fn parse_all(releases: &Releases) -> Vec<Parsed<'_>> {
    releases
        .releases
        .iter()
        .filter_map(|release| {
            Some(Parsed {
                release,
                version: Version::parse(&release.version).ok()?,
                gpui: Version::parse(&release.gpui).ok()?,
            })
        })
        .collect()
}

/// `0.x`: a minor bump is breaking. `>=1`: same major is enough.
fn compatible(a: &Version, b: &Version) -> bool {
    a.major == b.major && (a.major != 0 || a.minor == b.minor)
}

fn distance(a: &Version, b: &Version) -> (u64, u64, u64) {
    (
        a.major.abs_diff(b.major),
        a.minor.abs_diff(b.minor),
        a.patch.abs_diff(b.patch),
    )
}

/// Lowest version the requirement admits, from its first comparator.
/// `None` when the requirement has no comparators (`*`).
fn req_minimum(req: &semver::VersionReq) -> Option<Version> {
    let c = req.comparators.first()?;
    Some(Version::new(
        c.major,
        c.minor.unwrap_or(0),
        c.patch.unwrap_or(0),
    ))
}

pub fn pick_release(releases: &Releases, dep: &GpuiDep) -> Pick {
    let parsed = parse_all(releases);
    let newest = |items: &mut dyn Iterator<Item = &Parsed<'_>>| {
        items
            .max_by(|a, b| a.version.cmp(&b.version))
            .map(|p| p.release.clone())
    };

    match dep {
        GpuiDep::CratesIo(req) => {
            let Some(min) = req_minimum(req) else {
                // `*` accepts any gpui, so the newest release matches.
                return match newest(&mut parsed.iter()) {
                    Some(r) => Pick::Matched(r),
                    None => Pick::NoMatch { nearest: None },
                };
            };
            if let Some(r) = newest(&mut parsed.iter().filter(|p| compatible(&p.gpui, &min))) {
                return Pick::Matched(r);
            }
            let nearest = parsed
                .iter()
                .min_by(|a, b| {
                    distance(&a.gpui, &min)
                        .cmp(&distance(&b.gpui, &min))
                        .then_with(|| b.version.cmp(&a.version))
                })
                .map(|p| p.release.clone());
            Pick::NoMatch { nearest }
        }
        GpuiDep::Git { .. } | GpuiDep::Path(_) => {
            let kind = if matches!(dep, GpuiDep::Git { .. }) {
                "git rev"
            } else {
                "path"
            };
            match newest(&mut parsed.iter()) {
                Some(release) => {
                    let warning = format!(
                        "tested against gpui {}; you're on a {kind} dependency",
                        release.gpui
                    );
                    Pick::Untested { release, warning }
                }
                None => Pick::NoMatch { nearest: None },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use semver::VersionReq;
    use std::path::PathBuf;

    fn rel(tag: &str, version: &str, gpui: &str) -> Release {
        Release {
            tag: tag.into(),
            version: version.into(),
            gpui: gpui.into(),
        }
    }
    fn rels(r: Vec<Release>) -> Releases {
        Releases {
            schema: 1,
            releases: r,
        }
    }
    fn req(s: &str) -> GpuiDep {
        GpuiDep::CratesIo(VersionReq::parse(s).unwrap())
    }

    #[test]
    fn exact_minor_match() {
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.2.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.4")),
            Pick::Matched(rel("v0.2.0", "0.2.0", "0.3.0"))
        );
    }

    #[test]
    fn newest_of_several_matches() {
        let r = rels(vec![
            rel("v0.2.0", "0.2.0", "0.3.0"),
            rel("v0.1.0", "0.1.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.0")),
            Pick::Matched(rel("v0.2.0", "0.2.0", "0.3.0"))
        );
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.3.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.0")),
            Pick::Matched(rel("v0.2.0", "0.2.0", "0.3.0"))
        );
    }

    #[test]
    fn newest_compares_semver_not_strings() {
        let r = rels(vec![
            rel("v0.9.0", "0.9.0", "0.3.0"),
            rel("v0.10.0", "0.10.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.0")),
            Pick::Matched(rel("v0.10.0", "0.10.0", "0.3.0"))
        );
    }

    #[test]
    fn minor_bump_does_not_match() {
        let r = rels(vec![rel("v0.1.0", "0.1.0", "0.3.0")]);
        assert_eq!(
            pick_release(&r, &req("^0.4.0")),
            Pick::NoMatch {
                nearest: Some(rel("v0.1.0", "0.1.0", "0.3.0"))
            }
        );
    }

    #[test]
    fn major_one_same_major_matches() {
        let r = rels(vec![rel("v1.0.0", "1.0.0", "1.2.0")]);
        assert_eq!(
            pick_release(&r, &req("^1.5.0")),
            Pick::Matched(rel("v1.0.0", "1.0.0", "1.2.0"))
        );
        assert!(matches!(
            pick_release(&r, &req("^2.0.0")),
            Pick::NoMatch { .. }
        ));
    }

    #[test]
    fn nearest_prefers_smallest_distance_then_newer() {
        let r = rels(vec![
            rel("a", "0.1.0", "0.1.0"),
            rel("b", "0.2.0", "0.3.0"),
            rel("c", "0.3.0", "0.5.0"),
        ]);
        // 0.4 is one minor from both 0.3 and 0.5; tie goes to newer release (c).
        assert_eq!(
            pick_release(&r, &req("^0.4.0")),
            Pick::NoMatch {
                nearest: Some(rel("c", "0.3.0", "0.5.0"))
            }
        );
    }

    #[test]
    fn wildcard_matches_newest() {
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.2.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("*")),
            Pick::Matched(rel("v0.2.0", "0.2.0", "0.3.0"))
        );
    }

    #[test]
    fn git_dep_is_untested_newest() {
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.2.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        let dep = GpuiDep::Git {
            url: "https://x".into(),
            rev: None,
        };
        match pick_release(&r, &dep) {
            Pick::Untested { release, warning } => {
                assert_eq!(release.tag, "v0.2.0");
                assert!(
                    warning.contains("0.3.0") && warning.contains("git"),
                    "{warning}"
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn path_dep_is_untested_newest() {
        let r = rels(vec![rel("v0.2.0", "0.2.0", "0.3.0")]);
        match pick_release(&r, &GpuiDep::Path(PathBuf::from("../gpui"))) {
            Pick::Untested { warning, .. } => assert!(warning.contains("path"), "{warning}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn empty_releases_no_match() {
        assert_eq!(
            pick_release(&rels(vec![]), &req("^0.3.0")),
            Pick::NoMatch { nearest: None }
        );
        let dep = GpuiDep::Path(PathBuf::from("."));
        assert_eq!(
            pick_release(&rels(vec![]), &dep),
            Pick::NoMatch { nearest: None }
        );
    }

    #[test]
    fn unparsable_releases_are_skipped() {
        let r = rels(vec![
            rel("bad1", "0.9.0", "not-semver"),
            rel("bad2", "oops", "0.3.0"),
            rel("good", "0.1.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.0")),
            Pick::Matched(rel("good", "0.1.0", "0.3.0"))
        );
        assert_eq!(
            pick_release(&r, &req("^0.4.0")),
            Pick::NoMatch {
                nearest: Some(rel("good", "0.1.0", "0.3.0"))
            }
        );
        let only_bad = rels(vec![rel("bad", "x", "y")]);
        assert_eq!(
            pick_release(&only_bad, &req("^0.3.0")),
            Pick::NoMatch { nearest: None }
        );
    }
}
