// audited: 2026-11-29
//! A scratch landing for the land tests: a bare origin, a clone to land from, and a stand-in GitHub client.
//!
//! tools/land/overview.md
//!
//! Main is seeded with a ledger of two rows and a `Makefile` whose `qa`
//! records the base it was given in `qa.log` beside the clone, and fails while
//! the tree holds a file named `qa-fails`. The stand-in is
//! `tests/fixtures/land/gh.lisp`, reached through a wrapper script, because
//! the tool runs its client as one program.

use super::{repo_root, write_fixture, ScratchDir};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The seeded ledger: rows `a` and `c`, so a row `b` has a place between.
#[allow(dead_code)]
pub const LEDGER: &str = "tests/ledger/residue-1.lisp";

/// The ledger's text with one `["tests/NAME.lisp" :residue N]` row per entry.
#[allow(dead_code)]
pub fn ledger(rows: &[(&str, u32)]) -> String {
    let mut text = String::from("(elle/epoch 19)\n(producer \"elle test\")\n");
    for (name, n) in rows {
        text.push_str(&format!("[\"tests/{name}.lisp\" :residue {n}]\n"));
    }
    text
}

/// One pull request of the client's state, its fields in the stand-in's
/// names. EXTRA appends fields such as `,"on-queue":"merge"`; it is open
/// unless EXTRA names a state.
#[allow(dead_code)]
pub fn pr(number: u32, head: &str, base: &str, labels: &[&str], extra: &str) -> String {
    let labels: Vec<String> = labels.iter().map(|l| format!("\"{l}\"")).collect();
    let state = if extra.contains("\"state\"") {
        ""
    } else {
        ",\"state\":\"OPEN\""
    };
    format!(
        "{{\"number\":{number},\"head\":\"{head}\",\"base\":\"{base}\",\"labels\":[{}]{state}{extra}}}",
        labels.join(",")
    )
}

#[allow(dead_code)]
const MAKEFILE: &str = "qa:\n\t@echo \"$(BASE)\" >> ../qa.log\n\t@test ! -e qa-fails\n";

/// `git ARGS…` in `dir`, which must succeed: its stdout, trimmed.
#[allow(dead_code)]
pub fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args([
            "-c",
            "user.name=land",
            "-c",
            "user.email=land@example.invalid",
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

#[allow(dead_code)]
pub struct Landing {
    dir: ScratchDir,
}

#[allow(dead_code)]
impl Landing {
    pub fn new(tag: &str) -> Landing {
        let dir = ScratchDir::new(tag);
        git_in(
            dir.path(),
            &["init", "-q", "--bare", "-b", "main", "origin.git"],
        );
        git_in(dir.path(), &["clone", "-q", "origin.git", "work"]);
        let l = Landing { dir };
        l.commit(
            &[
                ("Makefile", MAKEFILE),
                (LEDGER, &ledger(&[("a", 0), ("c", 0)])),
            ],
            "seed",
        );
        l.git(&["push", "-q", "origin", "HEAD:main"]);
        std::fs::write(l.dir.join("gh.log"), "").expect("write the client's log");
        let wrapper = format!(
            "#!/bin/sh\nexec '{}' '{}' '{}' \"$@\"\n",
            env!("CARGO_BIN_EXE_elle"),
            repo_root().join("tests/fixtures/land/gh.lisp").display(),
            l.dir.join("state.json").display()
        );
        write_fixture(l.dir.path(), "gh", &wrapper);
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(l.dir.join("gh"), std::fs::Permissions::from_mode(0o755))
            .expect("make the client executable");
        l.prs("[]");
        l
    }

    pub fn work(&self) -> PathBuf {
        self.dir.join("work")
    }

    pub fn git(&self, args: &[&str]) -> String {
        git_in(&self.work(), args)
    }

    /// Write each file in the clone and commit them all: the new commit.
    pub fn commit(&self, files: &[(&str, &str)], message: &str) -> String {
        for (rel, body) in files {
            write_fixture(&self.work(), rel, body);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    /// Check out a branch NAME made at FROM in the clone.
    pub fn branch(&self, name: &str, from: &str) {
        self.git(&["checkout", "-q", "-B", name, from]);
    }

    /// Push the clone's BRANCH to the same name on origin.
    pub fn push(&self, branch: &str) {
        self.git(&["push", "-q", "-f", "origin", &format!("{branch}:{branch}")]);
    }

    /// The commit origin's BRANCH names, or None when origin has no such branch.
    pub fn origin_ref(&self, branch: &str) -> Option<String> {
        let out = Command::new("git")
            .args([
                "--git-dir",
                self.dir.join("origin.git").to_str().expect("utf-8"),
            ])
            .args([
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("refs/heads/{branch}"),
            ])
            .output()
            .expect("run git");
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    /// `git ARGS…` in the bare origin, which must succeed: its stdout, trimmed.
    pub fn origin(&self, args: &[&str]) -> String {
        git_in(&self.dir.join("origin.git"), args)
    }

    /// The subjects of the commits origin's BRANCH holds over its main, oldest first.
    pub fn subjects_over_main(&self, branch: &str) -> Vec<String> {
        let range = format!("main..{branch}");
        let text = self.origin(&["log", "--reverse", "--format=%s", &range]);
        text.lines().map(str::to_string).collect()
    }

    /// Squash HEAD_OID onto origin's main, as a queue landing it would.
    pub fn squash_onto_main(&self, head_oid: &str) {
        let tree = self.origin(&["rev-parse", &format!("{head_oid}^{{tree}}")]);
        let main = self.origin(&["rev-parse", "refs/heads/main"]);
        let squash = self.origin(&["commit-tree", &tree, "-p", &main, "-m", "squash"]);
        self.origin(&["update-ref", "refs/heads/main", &squash]);
    }

    /// Set the client's pull requests to the JSON array PRS.
    pub fn prs(&self, prs: &str) {
        let state = format!(
            "{{\"origin\":\"{}\",\"log\":\"{}\",\"prs\":{prs}}}",
            self.dir.join("origin.git").display(),
            self.dir.join("gh.log").display()
        );
        std::fs::write(self.dir.join("state.json"), state).expect("write the client's state");
    }

    /// The tool, landing from the clone through the stand-in client.
    pub fn land(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_elle"))
            .current_dir(repo_root())
            .arg("tools/land/main.lisp")
            .args(["--root", self.work().to_str().expect("utf-8 path")])
            .args(["--gh", self.dir.join("gh").to_str().expect("utf-8 path")])
            .args(["--poll", "0"])
            .args(args)
            .output()
            .expect("run tools/land/main.lisp")
    }

    /// Every call the client took, one per line.
    pub fn gh_log(&self) -> String {
        std::fs::read_to_string(self.dir.join("gh.log")).expect("read the client's log")
    }

    /// Every base `make qa` was given, one per line.
    pub fn qa_log(&self) -> String {
        std::fs::read_to_string(self.dir.join("qa.log")).unwrap_or_default()
    }
}

#[allow(dead_code)]
pub fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The tool refused, with the status a refusal exits with, and said WHY.
#[allow(dead_code)]
pub fn refused(out: &Output, why: &str) {
    assert_eq!(
        out.status.code(),
        Some(1),
        "a refusal exits 1:\n{}",
        stderr(out)
    );
    assert!(
        stderr(out).contains(why),
        "the refusal says {why:?}:\n{}",
        stderr(out)
    );
}

/// The tool landed, and exited 0.
#[allow(dead_code)]
pub fn landed(out: &Output) {
    assert!(out.status.success(), "the tool lands it:\n{}", stderr(out));
}
