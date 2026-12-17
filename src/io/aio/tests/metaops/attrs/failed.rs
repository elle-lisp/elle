// audited: 2026-12-17
//! A failed change, link or new entry, an access probe on a missing path, and a cancelled temporary file, on both platforms.
//!
//! docs/io/permissions.md
//! docs/io/files.md

use super::super::super::pathops::run;
use super::*;

/// A failure is an `:io-error` that names the primitive, and whose `:path`
/// names the path the operation acts on: the link for a symlink, the old path
/// for a link, the root for a temporary file. An access probe never fails.
#[test]
fn a_failed_change_names_its_path_and_an_access_probe_answers_false() {
    crate::value::arena::with_test_region(|| {
        let dir = ScratchDir::new("attrs-failed");
        let file = dir.join_str("file");
        std::fs::write(&file, "hello").unwrap();
        let missing = dir.join_str("missing");
        let m = || missing.clone();
        let ops = [
            FileOp::Chmod {
                path: m(),
                mode: Mode::FILE,
            },
            FileOp::Chown {
                path: m(),
                owner: Owner {
                    uid: Some(euid()),
                    gid: None,
                },
                follow: true,
            },
            FileOp::Chown {
                path: m(),
                owner: Owner {
                    uid: Some(euid()),
                    gid: None,
                },
                follow: false,
            },
            FileOp::SetTimes {
                path: m(),
                accessed: stamp(0.0),
                modified: None,
            },
            FileOp::Truncate { path: m(), len: 0 },
            FileOp::Symlink {
                target: file.clone(),
                link: format!("{missing}/link"),
            },
            FileOp::Link {
                from: m(),
                to: dir.join_str("to"),
            },
            FileOp::ReadLink { path: file.clone() },
            FileOp::Mkfifo {
                path: format!("{missing}/fifo"),
                mode: Mode::FILE,
            },
            FileOp::CreateNew {
                path: file.clone(),
                mode: Mode::FILE,
            },
            FileOp::MakeTemp { root: m() },
            FileOp::Statvfs { path: m() },
        ];
        for op in ops {
            let kind = op.kind();
            let named = op.path().to_string();
            let (path, msg) = run(op).expect_err("the operation fails");
            assert_eq!(path.as_deref(), Some(named.as_str()), "{kind:?}: :path");
            assert!(msg.contains("io-error"), "{kind:?}: an :io-error: {msg}");
            assert!(msg.contains(kind.primitive()), "{kind:?}: {msg}");
        }
        for test in [PathTest::Readable, PathTest::Writable, PathTest::Executable] {
            let probe = FileOp::Probe { path: m(), test };
            assert_eq!(run(probe), Ok(Answer::Bool(false)), "{test:?}");
        }
    });
}

/// A temporary file whose fiber is gone is removed when its completion is
/// retired, because nobody else learns its name. The uncancelled run after it
/// shows that the root is where the platform makes one.
#[test]
fn a_cancelled_temp_file_leaves_nothing_in_its_root() {
    crate::value::arena::with_test_region(|| {
        for backend in platforms() {
            let root = ScratchDir::new("attrs-cancelled-tmp");
            let op = FileOp::MakeTemp {
                root: root.as_str().to_string(),
            };
            let req = IoRequest::unbounded(IoOp::File(op.clone()), Value::NIL);
            let id = backend
                .submit(&req, crate::io::pending::Submitter::for_test())
                .unwrap();
            cancel_answers(&backend, id, "mktemp");
            let left = std::fs::read_dir(root.as_str()).unwrap().count();
            assert_eq!(left, 0, "nothing is left in the root");

            assert!(matches!(run_on(&backend, op), Ok(Answer::Text(_))));
            let kept = std::fs::read_dir(root.as_str()).unwrap().count();
            assert_eq!(kept, 1, "an uncancelled one stays");
        }
    });
}
