//! Architecture rules for `src/dashboard`, checked with ArchUnitRust (crate `archunit`).
//!
//! - `domain` is pure: it depends on no other file of the crate and on no crate but `std`
//!   and `serde_json`, and it does no I/O.
//! - `application` (use cases and ports) depends only on `domain` and itself, with the same
//!   crate and I/O limits, and knows nothing of HTTP (`Reply`, `ApiRequest`, `tiny_http`).
//!
//! ArchUnitRust follows `use` trees, `super::`/`crate::` paths and fully qualified calls, but
//! only resolves dependencies to crate names, so `std::fs` and `std` look the same to it. The
//! I/O and HTTP rules therefore read each file as Rust syntax (`syn`) and check every path it
//! names: `use` trees with groups and renames, paths in code and types, macro names, and paths
//! written inside macro arguments. Spacing and comments do not matter, and string contents are
//! not paths. Not seen: names produced by macros, items reached through a glob import, and
//! code reached through a re-export of another module's items under a local name.
//!
//! Every rule is also run against a small fixture crate, once clean and once per planted
//! violation, so a rule that silently stops matching fails this test.

use archunit::{pattern, project_files_in, Checkable, FileInfo, ImportKind};
use proc_macro2::{TokenStream, TokenTree};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use syn::visit::{self, Visit};

const DOMAIN: &str = "src/dashboard/domain/**";
const APPLICATION: &str = "src/dashboard/application/**";

/// Paths a file must not name.
struct Bans {
    /// Matched from the start of a path, segment by segment: `std::fs` bans `std::fs` and
    /// `std::fs::read`, not `std::fsx`.
    prefixes: &'static [&'static str],
    /// Matched against any segment, for types that may be reached by any route.
    names: &'static [&'static str],
    /// Macro names, matched against the last segment of a macro path.
    macros: &'static [&'static str],
}

// I/O, clocks and printing: what pure code must not use.
const DOMAIN_BANS: Bans = Bans {
    prefixes: &[
        "std::fs",
        "std::io",
        "std::net",
        "std::process",
        "std::thread",
        "std::env",
    ],
    names: &["SystemTime", "Instant"],
    macros: &["print", "println", "eprint", "eprintln", "dbg"],
};

// What use cases must not use, in addition to the domain bans.
const APPLICATION_BANS: Bans = Bans {
    prefixes: &["tiny_http", "anyhow"],
    names: &["Reply", "ApiRequest"],
    macros: &[],
};

type Check = fn(&Path) -> Result<usize, String>;

fn count(result: archunit::CheckResult) -> Result<usize, String> {
    result.map(|v| v.len()).map_err(|e| e.to_string())
}

/// One path a file names, as segments. A macro call is marked so that a function that
/// happens to share a macro's name is not taken for it.
#[derive(Debug, PartialEq)]
struct Named {
    segments: Vec<String>,
    from_use: bool,
    macro_call: bool,
}

#[derive(Default)]
struct Collector {
    named: Vec<Named>,
    // Local names a `use` renamed (`use std::io as sio;`), with the index of their path.
    renames: Vec<(String, usize)>,
}

impl Collector {
    fn push(&mut self, segments: Vec<String>, from_use: bool, macro_call: bool) {
        if !segments.is_empty() {
            self.named.push(Named {
                segments,
                from_use,
                macro_call,
            });
        }
    }

    fn use_tree(&mut self, prefix: &mut Vec<String>, tree: &syn::UseTree) {
        match tree {
            syn::UseTree::Path(p) => {
                prefix.push(p.ident.to_string());
                self.use_tree(prefix, &p.tree);
                prefix.pop();
            }
            syn::UseTree::Name(n) if n.ident == "self" => self.push(prefix.clone(), true, false),
            syn::UseTree::Name(n) => {
                let mut full = prefix.clone();
                full.push(n.ident.to_string());
                self.push(full, true, false);
            }
            syn::UseTree::Rename(r) => {
                let mut full = prefix.clone();
                if r.ident != "self" {
                    full.push(r.ident.to_string());
                }
                self.push(full, true, false);
                // Remember the local name, so later uses of it expand to the full path.
                self.renames
                    .push((r.rename.to_string(), self.named.len() - 1));
            }
            syn::UseTree::Glob(_) => self.push(prefix.clone(), true, false),
            syn::UseTree::Group(g) => {
                for tree in &g.items {
                    self.use_tree(prefix, tree);
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.use_tree(&mut Vec::new(), &item.tree);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments = path.segments.iter().map(|s| s.ident.to_string()).collect();
        self.push(segments, false, false);
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let segments = mac
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect();
        self.push(segments, false, true);
        // Macro arguments are not parsed as Rust; read the paths written in their tokens.
        let mut run = Vec::new();
        self.macro_tokens(mac.tokens.clone(), &mut run);
        self.push(run, false, false);
    }
}

impl Collector {
    // Collects `a::b::c` runs of identifiers joined by `::`, at any nesting depth.
    fn macro_tokens(&mut self, tokens: TokenStream, run: &mut Vec<String>) {
        let mut colons = 0;
        for token in tokens {
            match token {
                TokenTree::Ident(ident) => {
                    if colons != 2 {
                        self.push(std::mem::take(run), false, false);
                    }
                    run.push(ident.to_string());
                    colons = 0;
                }
                TokenTree::Punct(p) if p.as_char() == ':' && colons < 2 => colons += 1,
                TokenTree::Group(group) => {
                    self.push(std::mem::take(run), false, false);
                    let mut inner = Vec::new();
                    self.macro_tokens(group.stream(), &mut inner);
                    self.push(inner, false, false);
                    colons = 0;
                }
                _ => {
                    self.push(std::mem::take(run), false, false);
                    colons = 0;
                }
            }
        }
    }
}

/// Every path `source` names. A path that starts with a name brought in by `use` is
/// expanded to the full path: after `use std::time;`, `time::Instant` reads as
/// `std::time::Instant`.
fn named_paths(source: &str) -> Result<Vec<Named>, String> {
    let file = syn::parse_file(source).map_err(|e| e.to_string())?;
    let mut collector = Collector::default();
    collector.visit_file(&file);
    let mut local: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for named in collector.named.iter().filter(|n| n.from_use) {
        let last = named.segments.last().unwrap();
        if last != "*" {
            local.insert(last.clone(), named.segments.clone());
        }
    }
    for (name, index) in &collector.renames {
        local.insert(name.clone(), collector.named[*index].segments.clone());
    }
    for named in collector.named.iter_mut().filter(|n| !n.from_use) {
        if let Some(full) = local.get(&named.segments[0]) {
            named.segments.splice(0..1, full.iter().cloned());
        }
    }
    Ok(collector.named)
}

/// The banned paths `source` names, as `a::b` (macros as `name!`).
fn banned_paths(source: &str, bans: &[&Bans]) -> Result<Vec<String>, String> {
    let starts_with = |segments: &[String], prefix: &str| {
        let prefix: Vec<_> = prefix.split("::").collect();
        segments.len() >= prefix.len() && segments.iter().zip(&prefix).all(|(a, b)| a == b)
    };
    Ok(named_paths(source)?
        .into_iter()
        .filter(|n| {
            bans.iter().any(|b| {
                if n.macro_call {
                    return b.macros.iter().any(|m| n.segments.last().unwrap() == m);
                }
                b.prefixes.iter().any(|p| starts_with(&n.segments, p))
                    || n.segments.iter().any(|s| b.names.contains(&s.as_str()))
            })
        })
        .map(|n| n.segments.join("::") + if n.macro_call { "!" } else { "" })
        .collect())
}

// A file that does not parse fails the rule.
fn follows(file: &FileInfo, bans: &[&Bans]) -> bool {
    banned_paths(&file.content, bans).is_ok_and(|found| found.is_empty())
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
                    .adhere_to(|f| follows(f, &[&DOMAIN_BANS]), "uses I/O or printing")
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
                            |f| follows(f, &[&DOMAIN_BANS, &APPLICATION_BANS]),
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
fn path_rules_read_use_groups_spacing_renames_and_macro_arguments() {
    let source = r#"
use std::{collections::BTreeMap, fs::{self, read}, io as sio};
use std::time;
// std::net in a comment is not code
fn f(_: BTreeMap<u8, u8>) {
    let _ = "std::process in a string is data";
    let _ = std :: env :: var("x");
    let _ = time::Instant::now();
    let _ = sio::stdin();
    let _ = format!("{:?}", std::thread::current());
    println!("x");
}
fn println() {}
fn g() { println(); }
"#;
    let found = banned_paths(source, &[&DOMAIN_BANS]).unwrap();
    assert_eq!(
        found,
        [
            "std::fs",
            "std::fs::read",
            "std::io",
            "std::env::var",
            "std::time::Instant::now",
            "std::io::stdin",
            "std::thread::current",
            "println!",
        ]
    );
    let allowed = "use std::{collections::BTreeSet, fmt::Write};\nfn f(_: std::collections::BTreeMap<u8, u8>) {}\n";
    assert_eq!(
        banned_paths(allowed, &[&DOMAIN_BANS]).unwrap(),
        Vec::<String>::new()
    );
    assert!(banned_paths("fn (", &[&DOMAIN_BANS]).is_err());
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
    (
        "src/dashboard/domain/c.rs",
        "use std::{collections::BTreeSet, fmt};\npub fn c(_: BTreeSet<u8>, _: fmt::Error) -> &'static str { \"println! std::fs\" }\n",
    ),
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
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "use std::{collections::BTreeMap, fs};\npub fn c(_: BTreeMap<u8, u8>) { let _ = fs::read(\"x\"); }\n",
    ),
    (
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "pub fn c() { let _ = std :: io :: stdin(); }\n",
    ),
    (
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "use std::time as clock;\npub fn c() { let _ = clock::SystemTime::now(); }\n",
    ),
    (
        "domain does no I/O and prints nothing",
        "src/dashboard/domain/c.rs",
        "pub fn c() -> String { format!(\"{:?}\", std::env::args()) }\n",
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
