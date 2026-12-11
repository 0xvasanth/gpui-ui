//! Choose which registry release matches the user's gpui dependency.

use semver::{Comparator, Op, Version, VersionReq};

use crate::project::GpuiDep;
use crate::schema::{Release, Releases};
use crate::validate::is_tag;

#[derive(Debug, Clone, PartialEq)]
pub enum Pick {
    Matched(Release),
    Untested { release: Release, warning: String },
    NoMatch { nearest: Option<Release> },
}

/// A release with a valid tag whose `version` and `gpui` both parsed as
/// semver. Others are skipped; [`invalid_releases`] reports them.
struct Parsed<'a> {
    release: &'a Release,
    version: Version,
    gpui: Version,
}

/// One message per release that [`pick_release`] has to ignore because its
/// tag is unsafe to put in a URL (see [`is_tag`]) or its `version` or `gpui`
/// is not a full semver version (`x.y.z`), naming the entry and the
/// problem.
pub fn invalid_releases(releases: &Releases) -> Vec<String> {
    let mut problems = Vec::new();
    for r in &releases.releases {
        if !is_tag(&r.tag) {
            problems.push(format!(
                "ignoring release `{}` in releases.json: the tag may only use letters, digits, `.`, `_`, `-` and `/`, with no empty, `.` or `..` segment",
                r.tag
            ));
            continue;
        }
        for (field, value) in [("gpui", &r.gpui), ("version", &r.version)] {
            if Version::parse(value).is_err() {
                problems.push(format!(
                    "ignoring release `{}` in releases.json: {field} `{value}` is not a full x.y.z version",
                    r.tag
                ));
                break;
            }
        }
    }
    problems
}

fn parse_all(releases: &Releases) -> Vec<Parsed<'_>> {
    releases
        .releases
        .iter()
        .filter(|release| is_tag(&release.tag))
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

/// Lowest version a single comparator admits, or `None` for a pure upper
/// bound (`<`, `<=`). Missing minor/patch parts count as 0, so `=0.3` and
/// `0.3.*` start at 0.3.0, and `>` steps past the whole given prefix
/// (`>0.3` starts at 0.4.0, `>0.3.5` at 0.3.6).
fn lower_bound(c: &Comparator) -> Option<Version> {
    let full = Version::new(c.major, c.minor.unwrap_or(0), c.patch.unwrap_or(0));
    match c.op {
        Op::Exact | Op::GreaterEq | Op::Tilde | Op::Caret | Op::Wildcard => Some(full),
        Op::Greater => Some(match (c.minor, c.patch) {
            (Some(minor), Some(patch)) => Version::new(c.major, minor, patch + 1),
            (Some(minor), None) => Version::new(c.major, minor + 1, 0),
            _ => Version::new(c.major + 1, 0, 0),
        }),
        // Pure upper bounds, and any operator semver adds later.
        _ => None,
    }
}

/// Lowest version the whole requirement admits: comparators are ANDed, so
/// it is the highest of their lower bounds, in whatever order they appear.
/// `None` when no comparator sets a lower bound (`*`, `<0.4`, `<=0.3`).
fn req_minimum(req: &VersionReq) -> Option<Version> {
    req.comparators.iter().filter_map(lower_bound).max()
}

/// The version `nearest` is measured from when nothing matches: the
/// requirement's minimum, or else its first upper bound.
fn req_anchor(req: &VersionReq) -> Option<Version> {
    req_minimum(req).or_else(|| {
        req.comparators
            .first()
            .map(|c| Version::new(c.major, c.minor.unwrap_or(0), c.patch.unwrap_or(0)))
    })
}

/// Whether the release tagged `tag` is published and is one [`pick_release`]
/// would accept for `dep` (a match, or any release for a git or path
/// dependency, since those are never matched exactly). `locked` is the gpui
/// version in the project's Cargo.lock, if any.
pub fn is_acceptable(
    releases: &Releases,
    dep: &GpuiDep,
    locked: Option<&Version>,
    tag: &str,
) -> bool {
    let parsed = parse_all(releases);
    let Some(release) = parsed.iter().find(|p| p.release.tag == tag) else {
        return false;
    };
    match dep {
        GpuiDep::CratesIo(req) => matches(req, locked, &release.gpui),
        GpuiDep::Git { .. } | GpuiDep::Path(_) => true,
    }
}

/// The matching rule of [`pick_release`] for one release's gpui version.
fn matches(req: &VersionReq, locked: Option<&Version>, gpui: &Version) -> bool {
    match locked {
        Some(locked) => compatible(gpui, locked),
        None => series_admitted(req, gpui),
    }
}

/// The compatible series a version belongs to: `(major, minor)` for 0.x,
/// `(major, 0)` from 1.0 on.
fn series(v: &Version) -> (u64, u64) {
    (v.major, if v.major == 0 { v.minor } else { 0 })
}

/// Whether `req` admits some version in `gpui`'s compatible series (0.3.x
/// for 0.3.0). The lowest such version is the series start or the
/// requirement's own minimum, whichever is higher; the series has one iff
/// that version is in the series and admitted.
fn series_admitted(req: &VersionReq, gpui: &Version) -> bool {
    let start = Version::new(gpui.major, series(gpui).1, 0);
    let lowest = match req_minimum(req) {
        Some(min) if min > start => min,
        _ => start,
    };
    series(&lowest) == series(gpui) && req.matches(&lowest)
}

/// Picks the registry release for the user's gpui dependency.
///
/// Releases are matched against the gpui cargo actually builds with:
///
/// - With a Cargo.lock (`locked`), a release matches when its gpui is
///   compatible with the locked version (same major, and same minor for
///   0.x): a lock on 0.3.1 matches releases tested on 0.3.*.
/// - Without one, a release matches when the requirement admits a version
///   in the release's gpui series (`^0.3.4` admits 0.3.x, so a release
///   tested on 0.3.0 matches; `0` and `>=0.3` admit every later 0.x).
///
/// Among matches, the highest gpui series wins, as cargo resolves an open
/// requirement to the newest version it allows; then the newest release.
/// With no match, `nearest` is measured from the locked version, or the
/// requirement's minimum (else its first upper bound).
pub fn pick_release(releases: &Releases, dep: &GpuiDep, locked: Option<&Version>) -> Pick {
    let parsed = parse_all(releases);
    let newest = |items: &mut dyn Iterator<Item = &Parsed<'_>>| {
        items
            .max_by(|a, b| a.version.cmp(&b.version))
            .map(|p| p.release.clone())
    };

    match dep {
        GpuiDep::CratesIo(req) => {
            let matched = parsed
                .iter()
                .filter(|p| matches(req, locked, &p.gpui))
                .max_by(|a, b| {
                    series(&a.gpui)
                        .cmp(&series(&b.gpui))
                        .then_with(|| a.version.cmp(&b.version))
                });
            if let Some(r) = matched {
                return Pick::Matched(r.release.clone());
            }
            let Some(anchor) = locked.cloned().or_else(|| req_anchor(req)) else {
                return Pick::NoMatch { nearest: None };
            };
            let nearest = parsed
                .iter()
                .min_by(|a, b| {
                    distance(&a.gpui, &anchor)
                        .cmp(&distance(&b.gpui, &anchor))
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
            pick_release(&r, &req("^0.3.4"), None),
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
            pick_release(&r, &req("^0.3.0"), None),
            Pick::Matched(rel("v0.2.0", "0.2.0", "0.3.0"))
        );
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.3.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("^0.3.0"), None),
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
            pick_release(&r, &req("^0.3.0"), None),
            Pick::Matched(rel("v0.10.0", "0.10.0", "0.3.0"))
        );
    }

    #[test]
    fn minor_bump_does_not_match() {
        let r = rels(vec![rel("v0.1.0", "0.1.0", "0.3.0")]);
        assert_eq!(
            pick_release(&r, &req("^0.4.0"), None),
            Pick::NoMatch {
                nearest: Some(rel("v0.1.0", "0.1.0", "0.3.0"))
            }
        );
    }

    #[test]
    fn major_one_same_major_matches() {
        let r = rels(vec![rel("v1.0.0", "1.0.0", "1.2.0")]);
        assert_eq!(
            pick_release(&r, &req("^1.5.0"), None),
            Pick::Matched(rel("v1.0.0", "1.0.0", "1.2.0"))
        );
        assert!(matches!(
            pick_release(&r, &req("^2.0.0"), None),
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
            pick_release(&r, &req("^0.4.0"), None),
            Pick::NoMatch {
                nearest: Some(rel("c", "0.3.0", "0.5.0"))
            }
        );
    }

    fn three_minors() -> Releases {
        rels(vec![
            rel("v2", "0.2.0", "0.2.0"),
            rel("v3", "0.3.0", "0.3.0"),
            rel("v4", "0.4.0", "0.4.0"),
        ])
    }

    #[test]
    fn bounded_range_matches_whatever_the_order() {
        for r in [">=0.3, <0.4", "<0.4, >=0.3", ">=0.3.1, <=0.3.9"] {
            assert_eq!(
                pick_release(&three_minors(), &req(r), None),
                Pick::Matched(rel("v3", "0.3.0", "0.3.0")),
                "{r}"
            );
        }
    }

    #[test]
    fn upper_bound_alone_matches_newest_release_below_it() {
        assert_eq!(
            pick_release(&three_minors(), &req("<0.4"), None),
            Pick::Matched(rel("v3", "0.3.0", "0.3.0"))
        );
        assert_eq!(
            pick_release(&three_minors(), &req("<=0.2.5"), None),
            Pick::Matched(rel("v2", "0.2.0", "0.2.0"))
        );
        // Nothing below the bound: nearest is measured from the bound.
        let r = rels(vec![
            rel("v5", "0.5.0", "0.5.0"),
            rel("v9", "0.9.0", "0.9.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("<0.4"), None),
            Pick::NoMatch {
                nearest: Some(rel("v5", "0.5.0", "0.5.0"))
            }
        );
    }

    #[test]
    fn tilde_exact_and_greater_match_their_series() {
        let three = three_minors();
        let v3 = Pick::Matched(rel("v3", "0.3.0", "0.3.0"));
        assert_eq!(pick_release(&three, &req("~0.3.2"), None), v3);
        assert_eq!(pick_release(&three, &req("=0.3.1"), None), v3);
        assert_eq!(pick_release(&three, &req("0.3.*"), None), v3);
        // `>0.3` admits nothing in 0.3.x but all of 0.4.x.
        assert_eq!(
            pick_release(&three, &req(">0.3"), None),
            Pick::Matched(rel("v4", "0.4.0", "0.4.0"))
        );
        // `>0.2.9` is open-ended: cargo resolves the newest 0.x, so the 0.4
        // release (the old rule picked 0.2 from the lowest admitted 0.2.10).
        assert_eq!(
            pick_release(&three, &req(">0.2.9"), None),
            Pick::Matched(rel("v4", "0.4.0", "0.4.0"))
        );
        // Bounded inside a series: only that series.
        assert_eq!(pick_release(&three, &req(">=0.3.2, <0.3.5"), None), v3);
    }

    #[test]
    fn locked_version_decides_over_an_open_requirement() {
        let r = rels(vec![
            rel("r3", "0.1.0", "0.3.0"),
            rel("r4", "0.2.0", "0.4.0"),
        ]);
        let locked = Version::new(0, 3, 1);
        assert_eq!(
            pick_release(&r, &req(">=0.3"), Some(&locked)),
            Pick::Matched(rel("r3", "0.1.0", "0.3.0"))
        );
        assert!(is_acceptable(&r, &req(">=0.3"), Some(&locked), "r3"));
        assert!(!is_acceptable(&r, &req(">=0.3"), Some(&locked), "r4"));
        // Locked on a gpui no release targets: nearest from the lock.
        let locked = Version::new(0, 5, 0);
        assert_eq!(
            pick_release(&r, &req(">=0.3"), Some(&locked)),
            Pick::NoMatch {
                nearest: Some(rel("r4", "0.2.0", "0.4.0"))
            }
        );
    }

    #[test]
    fn acceptable_releases_follow_the_matching_rule() {
        let three = three_minors();
        assert!(is_acceptable(&three, &req("^0.3.4"), None, "v3"));
        assert!(!is_acceptable(&three, &req("^0.3.4"), None, "v4"));
        assert!(is_acceptable(&three, &req("<0.4"), None, "v2"));
        assert!(!is_acceptable(&three, &req("<0.4"), None, "v4"));
        assert!(!is_acceptable(&three, &req("^0.3"), None, "v-missing"));
        let git = GpuiDep::Git {
            url: "https://x".into(),
            rev: None,
        };
        assert!(is_acceptable(&three, &git, None, "v2"));
        assert!(!is_acceptable(&three, &git, None, "v-missing"));
    }

    #[test]
    fn invalid_releases_names_each_skipped_entry() {
        let r = rels(vec![
            rel("bad-gpui", "0.9.0", "0.3"),
            rel("bad-version", "oops", "0.3.0"),
            rel("good", "0.1.0", "0.3.0"),
        ]);
        assert_eq!(
            invalid_releases(&r),
            vec![
                "ignoring release `bad-gpui` in releases.json: gpui `0.3` is not a full x.y.z version"
                    .to_string(),
                "ignoring release `bad-version` in releases.json: version `oops` is not a full x.y.z version"
                    .to_string(),
            ]
        );
        assert!(invalid_releases(&rels(vec![rel("good", "0.1.0", "0.3.0")])).is_empty());
    }

    #[test]
    fn releases_with_unsafe_tags_are_ignored() {
        let r = rels(vec![
            rel("../../other/main", "0.2.0", "0.3.0"),
            rel("good", "0.1.0", "0.3.0"),
        ]);
        let invalid = invalid_releases(&r);
        assert_eq!(invalid.len(), 1, "{invalid:?}");
        assert!(
            invalid[0].contains("../../other/main") && invalid[0].contains("tag"),
            "{invalid:?}"
        );
        // The newer release would win, but its tag is unusable.
        assert_eq!(
            pick_release(&r, &req("^0.3"), None),
            Pick::Matched(rel("good", "0.1.0", "0.3.0"))
        );
        assert!(!is_acceptable(&r, &req("^0.3"), None, "../../other/main"));
    }

    #[test]
    fn open_requirements_match_what_cargo_resolves() {
        let two = rels(vec![
            rel("r2", "0.1.0", "0.2.0"),
            rel("r3", "0.2.0", "0.3.0"),
        ]);
        // `0` is ^0: cargo resolves the newest 0.x, so the 0.3 release.
        assert_eq!(
            pick_release(&two, &req("0"), None),
            Pick::Matched(rel("r3", "0.2.0", "0.3.0"))
        );
        assert_eq!(
            pick_release(&two, &req("~0"), None),
            Pick::Matched(rel("r3", "0.2.0", "0.3.0"))
        );
        let r = rels(vec![
            rel("r3", "0.1.0", "0.3.0"),
            rel("r4", "0.2.0", "0.4.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req(">=0.3, <0.5"), None),
            Pick::Matched(rel("r4", "0.2.0", "0.4.0"))
        );
        assert_eq!(
            pick_release(&r, &req(">=0.3"), None),
            Pick::Matched(rel("r4", "0.2.0", "0.4.0"))
        );
    }

    #[test]
    fn wildcard_matches_newest() {
        let r = rels(vec![
            rel("v0.1.0", "0.1.0", "0.2.0"),
            rel("v0.2.0", "0.2.0", "0.3.0"),
        ]);
        assert_eq!(
            pick_release(&r, &req("*"), None),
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
        match pick_release(&r, &dep, None) {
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
        match pick_release(&r, &GpuiDep::Path(PathBuf::from("../gpui")), None) {
            Pick::Untested { warning, .. } => assert!(warning.contains("path"), "{warning}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn empty_releases_no_match() {
        assert_eq!(
            pick_release(&rels(vec![]), &req("^0.3.0"), None),
            Pick::NoMatch { nearest: None }
        );
        let dep = GpuiDep::Path(PathBuf::from("."));
        assert_eq!(
            pick_release(&rels(vec![]), &dep, None),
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
            pick_release(&r, &req("^0.3.0"), None),
            Pick::Matched(rel("good", "0.1.0", "0.3.0"))
        );
        assert_eq!(
            pick_release(&r, &req("^0.4.0"), None),
            Pick::NoMatch {
                nearest: Some(rel("good", "0.1.0", "0.3.0"))
            }
        );
        let only_bad = rels(vec![rel("bad", "x", "y")]);
        assert_eq!(
            pick_release(&only_bad, &req("^0.3.0"), None),
            Pick::NoMatch { nearest: None }
        );
    }
}
