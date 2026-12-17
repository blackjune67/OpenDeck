//! Architecture rules for `src/dashboard`, checked with ArchUnitRust (crate `archunit`).
//! See docs/dashboard-refactoring-plan.md §3.
//!
//! - `domain` is pure: it depends on no other file of the crate and on no crate but `std`
//!   and `serde_json`, and it does no I/O.
//! - `application` (use cases and ports) depends only on `domain` and itself, with the same
//!   crate and I/O limits, and knows nothing of HTTP (`Reply`, `ApiRequest`, `tiny_http`).
//!
//! ArchUnitRust follows `use` trees, `super::`/`crate::` paths and fully qualified calls, but
//! only resolves dependencies to crate names, so `std::fs` and `std` look the same to it. A
//! text rule (comments removed) covers the I/O parts of `std` and macros that print.
//! Not seen: names produced by macros, and code reached through a re-export of another
//! module's items under a local name.
//!
//! Every rule is also run against a small fixture crate, once clean and once per planted
//! violation, so a rule that silently stops matching fails this test.

use archunit::{pattern, project_files_in, Checkable, FileInfo, ImportKind};
use std::path::{Path, PathBuf};

const DOMAIN: &str = "src/dashboard/domain/**";
const APPLICATION: &str = "src/dashboard/application/**";

// What pure code must not mention (after comments are removed).
const DOMAIN_TEXT_BANS: &[&str] = &[
    "std::fs",
    "std::io",
    "std::net",
    "std::process",
    "std::thread",
    "std::env",
    "SystemTime",
    "Instant",
    "print!",
    "println!",
    "eprintln!",
    "eprint!",
    "dbg!",
];

// What use cases must not mention, in addition to the domain bans.
const APPLICATION_TEXT_BANS: &[&str] = &["Reply", "ApiRequest", "tiny_http", "anyhow"];

type Check = fn(&Path) -> Result<usize, String>;

fn count(result: archunit::CheckResult) -> Result<usize, String> {
    result.map(|v| v.len()).map_err(|e| e.to_string())
}

// The code a text rule looks at: comments removed and string literals emptied.
// Raw strings (r"…") and char literals are not parsed; the dashboard domain does not use
// raw strings, and a quote in a char literal would only make the check stricter.
fn without_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("//") {
            rest = after.find('\n').map_or("", |i| &after[i..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |i| &after[i + 2..]);
        } else if rest.starts_with('"') {
            // Drop string contents: text in a literal is data, and a "//" in one is not a comment.
            let end = rest[1..]
                .char_indices()
                .scan(false, |escaped, (i, c)| {
                    let done = !*escaped && c == '"';
                    *escaped = !*escaped && c == '\\';
                    Some((i, done))
                })
                .find(|&(_, done)| done)
                .map_or(rest.len(), |(i, _)| i + 2);
            out.push_str("\"\"");
            rest = &rest[end..];
        } else {
            let c = rest.chars().next().unwrap();
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn no_banned_text(file: &FileInfo, bans: &[&str]) -> bool {
    let code = without_comments(&file.content);
    bans.iter().all(|ban| !code.contains(ban))
}

fn rules() -> Vec<(&'static str, Check)> {
    vec![
        ("domain depends only on domain files", |root| {
            count(
                project_files_in(root)
                    .in_path(DOMAIN)
                    .should_not()
                    .depend_on_files()
                    .in_path(pattern("src/**").except(DOMAIN))
                    .check(),
            )
        }),
        ("domain uses no crate but std and serde_json", |root| {
            count(
                project_files_in(root)
                    .in_path(DOMAIN)
                    .should_not()
                    .depend_on_external_modules()
                    .matching(pattern("*").except_all(["std", "serde_json"]))
                    .check(),
            )
        }),
        ("domain does no I/O and prints nothing", |root| {
            count(
                project_files_in(root)
                    .in_path(DOMAIN)
                    .should()
                    .adhere_to(
                        |f| no_banned_text(f, DOMAIN_TEXT_BANS),
                        "uses I/O or printing",
                    )
                    .check(),
            )
        }),
        (
            "application depends only on domain and application files",
            |root| {
                count(
                    project_files_in(root)
                        .in_path(APPLICATION)
                        .should_not()
                        .depend_on_files()
                        .in_path(pattern("src/**").except_all([DOMAIN, APPLICATION]))
                        .check(),
                )
            },
        ),
        ("application uses no crate but std and serde_json", |root| {
            count(
                project_files_in(root)
                    .in_path(APPLICATION)
                    .should_not()
                    .depend_on_external_modules()
                    .matching(pattern("*").except_all(["std", "serde_json"]))
                    .check(),
            )
        }),
        (
            "application does no I/O and knows nothing of HTTP",
            |root| {
                count(
                    project_files_in(root)
                        .in_path(APPLICATION)
                        .should()
                        .adhere_to(
                            |f| {
                                no_banned_text(f, DOMAIN_TEXT_BANS)
                                    && no_banned_text(f, APPLICATION_TEXT_BANS)
                            },
                            "uses I/O or HTTP types",
                        )
                        .check(),
                )
            },
        ),
        // `mod x;` in a parent and `use super::…` in the child are Rust's module tree, not a
        // design cycle, so `mod` edges are left out. Cycles between sibling files still fail.
        ("domain and application files have no cycles", |root| {
            count(
                project_files_in(root)
                    // domain and application: every dashboard subfolder except the adapters.
                    .in_path(
                        pattern("src/dashboard/**")
                            .except_all(["src/dashboard/*.rs", "src/dashboard/adapters/**"]),
                    )
                    .should()
                    .have_no_cycles()
                    .excluding_dependency_kinds([ImportKind::Mod])
                    .check(),
            )
        }),
    ]
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn dashboard_source_follows_every_architecture_rule() {
    for (name, check) in rules() {
        assert_eq!(check(&repo()), Ok(0), "{name}");
    }
}

#[test]
fn comment_stripping_keeps_code_and_strings() {
    let code = without_comments("a // std::fs\n/* std::io */ b \"// x \\\" println!\" c");
    assert_eq!(code, "a \n b \"\" c");
}

// ---- fixture crate: clean, then one planted violation per rule ----

const CLEAN: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nserde_json = \"1\"\ntiny_http = \"0.12\"\n",
    ),
    ("src/main.rs", "mod dashboard;\nmod util;\nfn main() {}\n"),
    ("src/util.rs", "pub fn text() {}\n"),
    (
        "src/dashboard/mod.rs",
        "mod application;\nmod domain;\npub struct Reply;\n",
    ),
    ("src/dashboard/application/mod.rs", "pub mod s;\n"),
    (
        "src/dashboard/application/s.rs",
        "use crate::dashboard::domain::b::B;\npub fn s(_: B) -> serde_json::Value { serde_json::Value::Null }\n",
    ),
    ("src/dashboard/domain/mod.rs", "pub mod a;\npub mod b;\npub mod c;\n"),
    (
        "src/dashboard/domain/a.rs",
        "use super::b::B;\nuse serde_json::Value;\n// std::fs is fine in a comment\npub fn a(_: Value, _: B) -> std::collections::BTreeMap<u8, u8> { Default::default() }\n",
    ),
    ("src/dashboard/domain/b.rs", "pub struct B;\n"),
    ("src/dashboard/domain/c.rs", "pub fn c() -> &'static str { \"println!\" }\n"),
];

const PLANTED: &[(&str, &str, &str)] = &[
    (
        "domain depends only on domain files",
        "src/dashboard/domain/c.rs",
        "pub fn c() { crate::util::text(); }\n",
    ),
    (
        "domain depends only on domain files",
        "src/dashboard/domain/c.rs",
        "use super::super::Reply;\npub fn c(_: Reply) {}\n",
    ),
    (
        "domain uses no crate but std and serde_json",
        "src/dashboard/domain/c.rs",
        "pub fn c() { let _ = tiny_http::Method::Get; }\n",
    ),
    (
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "pub fn c() { let _ = std::fs::read(\"x\"); }\n",
    ),
    (
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "pub fn c() { println!(\"x\"); }\n",
    ),
    (
        "domain and application files have no cycles",
        "src/dashboard/domain/b.rs",
        "pub struct B;\npub fn b() { super::a::a; }\n",
    ),
    (
        "domain and application files have no cycles",
        "src/dashboard/domain/b.rs",
        "pub struct B;\npub fn b() { crate::dashboard::application::s::s; }\n",
    ),
    (
        "application depends only on domain and application files",
        "src/dashboard/application/s.rs",
        "pub fn s() { crate::util::text(); }\n",
    ),
    (
        "application depends only on domain and application files",
        "src/dashboard/application/s.rs",
        "use super::super::Reply;\npub fn s(_: Reply) {}\n",
    ),
    (
        "application uses no crate but std and serde_json",
        "src/dashboard/application/s.rs",
        "pub fn s() { let _ = tiny_http::Method::Get; }\n",
    ),
    (
        "application does no I/O and knows nothing of HTTP",
        "src/dashboard/application/s.rs",
        "pub fn s() { let _ = std::net::TcpStream::connect(\"x\"); }\n",
    ),
    (
        "application does no I/O and knows nothing of HTTP",
        "src/dashboard/application/s.rs",
        "pub fn s(r: super::super::Reply) -> super::super::Reply { r }\n",
    ),
];

fn fixture(extra: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in CLEAN.iter().chain(extra) {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn failing(root: &Path) -> Vec<&'static str> {
    rules()
        .into_iter()
        .filter(|(_, check)| check(root) != Ok(0))
        .map(|(name, _)| name)
        .collect()
}

#[test]
fn fixture_crate_passes_every_rule() {
    let dir = fixture(&[]);
    assert_eq!(failing(dir.path()), Vec::<&str>::new());
}

#[test]
fn each_planted_violation_is_caught_by_its_rule() {
    let names: Vec<_> = rules().into_iter().map(|(name, _)| name).collect();
    for &(rule, file, text) in PLANTED {
        assert!(names.contains(&rule), "unknown rule {rule}");
        let dir = fixture(&[(file, text)]);
        let failed = failing(dir.path());
        assert!(
            failed.contains(&rule),
            "{file} should break \"{rule}\", broke {failed:?}"
        );
    }
}
