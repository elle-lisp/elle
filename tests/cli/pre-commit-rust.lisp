(elle/epoch 22)
;; audited: 2026-12-20
;; The commit hook formats a staged Rust file as it does a Lisp file, in a plain commit and a partial one, and formats no vendored file.
;; tests/cli/overview.md
;; CONTRIBUTING.md
;;
;; On a staged `.rs` file the hook runs rustfmt, then clippy and rustdoc over
;; the workspace, so each scratch repository here is a crate. Its first commit
;; is formatted, so clippy and rustdoc have nothing to object to.
;;
;; The trap the vendored scenario guards: rustfmt given one file never reads the
;; `#[rustfmt::skip]` on the `mod` line that declares it, so the hook alone can
;; keep a vendored table as its upstream wrote it.

(include-file "../runner/lib/harness.lisp")
(include-file "lib/pre-commit.lisp")

(defn crate-repo [root name]
  (let [r (scratch-repo root name)]
    (repo-seed r "Cargo.toml"
               (string "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\n"
                       "edition = \"2021\"\n\n[workspace]\n"))
    (repo-seed r "src/lib.rs"
               "//! Scratch.\n\n/// One.\npub fn one() -> u32 {\n    1\n}\n")
    r))

; A crate root that rustfmt reformats.
(def untidy-rs "//! Scratch.\n\n/// Two.\npub fn two()->u32{ 2 }\n")

(with-temp-dir dir
  (eprintln "scenario: a partial commit of an unformatted Rust file is refused")
  (let [r (crate-repo dir "partial-rust")]
    (repo-write r "src/lib.rs" untidy-rs)
    (assert (not (= 0 (get (repo-commit r ["--" "src/lib.rs"]) :exit)))
            "the hook must refuse a partial commit it reformatted")
    (assert (not (= (repo-read r "src/lib.rs") untidy-rs))
            "the hook formatted the file on disk")
    (at-head r)
    (let [out (repo-commit r ["--" "src/lib.rs"])]
      (assert (= out:exit 0)
              (string "the second attempt commits the formatted file: "
                      (transcript out))))
    (assert (= (repo-read r "src/lib.rs") (repo-head r "src/lib.rs"))
            "HEAD holds the disk's file")
    (at-head r))

  (eprintln "scenario: a plain commit leaves an unstaged Rust change unstaged")
  (let [r (crate-repo dir "unstaged-rust")]
    (repo-write r "src/lib.rs" untidy-rs)
    (must r ["add" "src/lib.rs"])
    (repo-write r "src/lib.rs"
                (string untidy-rs "\n/// Three.\npub fn three()->u32{ 3 }\n"))
    (let [out (repo-commit r [])]
      (assert (= out:exit 0) (string "the commit failed: " (transcript out))))
    (let [head (repo-head r "src/lib.rs")]
      (assert (and (string/contains? head "pub fn two() -> u32 {")
                   (not (string/contains? head "three")))
              (string "the commit takes the staged content, formatted, and nothing else: "
                      head)))
    (at-head r)
    (assert (string/contains? (repo-read r "src/lib.rs")
                              "pub fn three() -> u32 {")
            (string "the working copy keeps its unstaged change, formatted: "
                    (repo-read r "src/lib.rs"))))

  (eprintln "scenario: a vendored file is committed as its upstream wrote it")
  (let [r (crate-repo dir "vendored")]
    (repo-write r "src/vendor/COPYRIGHT" "Theirs.\n")
    (repo-write r "src/vendor/tables.rs" untidy-rs)
    (repo-write r "src/vendor/rules.lisp" untidy)
    (repo-write r "src/lib.rs" untidy-rs)
    (must r ["add" "src"])
    (let [out (repo-commit r [])]
      (assert (= out:exit 0) (string "the commit failed: " (transcript out))))
    (assert (= (repo-head r "src/vendor/tables.rs") untidy-rs)
            "HEAD holds the vendored Rust file byte for byte")
    (assert (= (repo-head r "src/vendor/rules.lisp") untidy)
            "HEAD holds the vendored Lisp file byte for byte")
    (assert (= (repo-read r "src/vendor/tables.rs") untidy-rs)
            "the hook left the vendored file on disk alone")
    (assert (string/contains? (repo-head r "src/lib.rs") "pub fn two() -> u32 {")
            "a file of ours in the same commit is formatted")
    (at-head r)))

(eprintln "all pre-commit-rust scenarios passed")
