// audited: 2026-11-29
// scripts/rise reads each total in the tree and at the base, and fails on a total that rose.
// docs/ratchet.md
//
// The counter-factual every test here shares: a total pinned in a ledger row
// failed as stale on each change that lowered it. So every such change
// rewrote one line, and two branches that each lowered a total conflicted
// there. Read against the base, a fall edits nothing and a rise still fails.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Output};

use crate::common::{repo_root, write_fixture, ScratchDir};

/// A policy stamped on its own policy date.
fn policy(date: &str) -> String {
    format!("# Policy\n\n<!-- audited: {date} -->\n<!-- policy: {date} -->\n\nThe rules.\n")
}

/// A document carrying `stamp`, or no stamp.
fn doc(stamp: Option<&str>) -> String {
    match stamp {
        Some(d) => format!("# Title\n\n<!-- audited: {d} -->\n\nbody\n"),
        None => "# Title\n\nbody\n".to_string(),
    }
}

/// A size ledger holding one `["path" :tokens N]` row per entry.
fn size_ledger(rows: &[(&str, u32)]) -> String {
    let mut text = String::from("(elle/epoch 19)\n(producer \"tests/ratchet/size.lisp\")\n");
    for (path, n) in rows {
        text.push_str(&format!("[\"{path}\" :tokens {n}]\n"));
    }
    text
}

/// `git ARGS…` in `root`, which must succeed: its stdout, trimmed.
fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=rise",
            "-c",
            "user.email=rise@example.invalid",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A repository whose first commit, the base, holds the files it was made with.
struct Repo {
    dir: ScratchDir,
    base: String,
}

impl Repo {
    fn new(tag: &str, files: &[(&str, String)]) -> Repo {
        let dir = ScratchDir::new(tag);
        git(dir.path(), &["init", "-q"]);
        for (rel, body) in files {
            write_fixture(dir.path(), rel, body);
        }
        let repo = Repo {
            dir,
            base: String::new(),
        };
        repo.commit();
        let base = git(repo.dir.path(), &["rev-parse", "HEAD"]);
        Repo { base, ..repo }
    }

    /// Write `body` at `rel` and stage it, as a change on its way to a commit.
    fn write(&self, rel: &str, body: &str) -> &Repo {
        write_fixture(self.dir.path(), rel, body);
        git(self.dir.path(), &["add", "-A"]);
        self
    }

    fn commit(&self) {
        git(self.dir.path(), &["add", "-A"]);
        git(self.dir.path(), &["commit", "-q", "-m", "a change"]);
    }

    /// `scripts/rise --root ROOT BASE`, run from the checkout that holds it.
    fn rise(&self, base: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_elle"))
            .current_dir(repo_root())
            .arg("scripts/rise")
            .args([
                "--root",
                self.dir.path().to_str().expect("utf-8 path"),
                base,
            ])
            .output()
            .expect("run scripts/rise")
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Every `name<TAB>base<TAB>tree` line the script printed.
fn totals(out: &Output) -> BTreeMap<String, (i64, i64)> {
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut f = line.split('\t');
            let name = f.next()?.to_string();
            let base = f.next()?.parse().ok()?;
            let tree = f.next()?.parse().ok()?;
            Some((name, (base, tree)))
        })
        .collect()
}

/// The script refused, with the status a refusal exits with, and named `total`.
fn refused(out: &Output, total: &str) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "a total that rose refuses the tree:\n{}",
        stderr(out)
    );
    assert!(
        stderr(out).contains(total),
        "the refusal names {total}:\n{}",
        stderr(out)
    );
}

fn passed(out: &Output) {
    assert!(
        out.status.success(),
        "no total rose, so the tree passes:\n{}",
        stderr(out)
    );
}

fn audited(tag: &str, a: Option<&str>) -> Repo {
    Repo::new(
        tag,
        &[("DOCUMENTATION.md", policy("2026-06-01")), ("a.md", doc(a))],
    )
}

#[test]
fn a_count_that_fell_passes_and_says_where_it_stands() {
    let r = audited("rise-fall", None);
    r.write("a.md", &doc(Some("2026-06-02")));
    let out = r.rise(&r.base);
    passed(&out);
    assert_eq!(totals(&out).get("unstamped"), Some(&(1, 0)), "{out:?}");
}

#[test]
fn a_file_that_lost_its_stamp_fails() {
    let r = audited("rise-unstamped", Some("2026-06-02"));
    r.write("a.md", &doc(None));
    let out = r.rise(&r.base);
    refused(&out, "unstamped");
    assert_eq!(totals(&out).get("unstamped"), Some(&(0, 1)), "{out:?}");
}

#[test]
fn a_new_deviation_stamp_fails() {
    let r = audited("rise-deviation", Some("2026-06-02"));
    r.write("a.md", &doc(Some("2026-06-03 (#12)")));
    refused(&r.rise(&r.base), "deviation");
}

#[test]
fn the_files_before_the_policy_rise_freely_when_the_policy_date_moves() {
    // A rule change returns every file stamped before it to the queue, and
    // nothing the change could do would hold the count down.
    let r = audited("rise-policy", Some("2026-07-01"));
    r.write("DOCUMENTATION.md", &policy("2026-08-01"));
    let out = r.rise(&r.base);
    passed(&out);
    assert_eq!(totals(&out).get("before-policy"), Some(&(0, 1)), "{out:?}");
}

#[test]
fn the_files_before_the_policy_may_not_rise_under_the_same_policy_date() {
    // The counter-factual: a script that let this count rise always passed a
    // stamp moved back before the policy.
    let r = audited("rise-before", Some("2026-07-01"));
    r.write("a.md", &doc(Some("2026-05-01")));
    refused(&r.rise(&r.base), "before-policy");
}

#[test]
fn the_excess_is_each_bound_less_its_files_cap() {
    // The counter-factual: a source's cap held to the document charges it
    // 1,500 more, and a sum of the bounds alone reads 7,500.
    let ledger = size_ledger(&[("src/a.rs", 3000), ("docs/big.md", 4500)]);
    let r = Repo::new(
        "rise-excess",
        &[
            ("DOCUMENTATION.md", policy("2026-06-01")),
            ("tests/ledger/size-1.lisp", ledger),
        ],
    );
    let out = r.rise(&r.base);
    passed(&out);
    assert_eq!(totals(&out).get("excess"), Some(&(1000, 1000)), "{out:?}");
}

#[test]
fn a_size_row_that_arrives_raises_the_excess_and_fails() {
    let r = Repo::new(
        "rise-arrival",
        &[
            ("DOCUMENTATION.md", policy("2026-06-01")),
            (
                "tests/ledger/size-1.lisp",
                size_ledger(&[("src/a.rs", 3000)]),
            ),
        ],
    );
    r.write(
        "tests/ledger/size-2.lisp",
        &size_ledger(&[("src/b.rs", 3500)]),
    );
    let out = r.rise(&r.base);
    refused(&out, "excess");
    assert_eq!(totals(&out).get("excess"), Some(&(500, 1500)), "{out:?}");
}

#[test]
fn a_size_row_that_falls_passes() {
    let r = Repo::new(
        "rise-shrink",
        &[
            ("DOCUMENTATION.md", policy("2026-06-01")),
            (
                "tests/ledger/size-1.lisp",
                size_ledger(&[("src/a.rs", 3500)]),
            ),
        ],
    );
    r.write(
        "tests/ledger/size-1.lisp",
        &size_ledger(&[("src/a.rs", 3000)]),
    );
    passed(&r.rise(&r.base));
}

#[test]
fn the_base_is_the_commit_named_and_not_head() {
    // The counter-factual: a script that read HEAD failed a branch whose own
    // earlier commit lowered a count, though the base held it higher still.
    let r = Repo::new(
        "rise-head",
        &[
            ("DOCUMENTATION.md", policy("2026-06-01")),
            ("a.md", doc(None)),
            ("b.md", doc(None)),
        ],
    );
    r.write("a.md", &doc(Some("2026-06-02")))
        .write("b.md", &doc(Some("2026-06-02")))
        .commit();
    r.write("b.md", &doc(None));
    let out = r.rise(&r.base);
    passed(&out);
    assert_eq!(totals(&out).get("unstamped"), Some(&(2, 1)), "{out:?}");
    refused(&r.rise("HEAD"), "unstamped");
}

#[test]
fn a_base_that_names_no_commit_is_refused() {
    let r = audited("rise-nobase", None);
    let out = r.rise("no-such-revision");
    assert_eq!(
        out.status.code(),
        Some(2),
        "a base git cannot resolve reads nothing, so the script refuses it:\n{}",
        stderr(&out)
    );
}
