// audited: 2026-12-15
//! The operations that set permissions, owners and times, make links and new entries, and read a link or a filesystem, on both platforms.
//!
//! docs/io/permissions.md
//! docs/io/files.md

use super::super::pathops::{platforms, run, run_on, Answer};
use super::*;
use crate::io::request::{FileOp, Mode, Owner, PathTest, Stamp};
use crate::scratch::ScratchDir;
use std::os::unix::fs::{FileTypeExt, MetadataExt};

/// The permission bits of what `path` names, without following a symlink.
fn mode_of(path: &str) -> u32 {
    std::fs::symlink_metadata(path).unwrap().mode() & 0o7777
}

fn mode(bits: i64) -> Mode {
    Mode::new(bits).expect("a mode from 0 to 0o7777")
}

fn stamp(seconds: f64) -> Option<Stamp> {
    Some(Stamp::from_seconds(seconds).expect("a finite time"))
}

/// The effective user ID, which owns each file this process makes.
fn euid() -> u32 {
    unsafe { libc::geteuid() }
}

/// A mode is an integer from 0 to 0o7777, and nothing else.
#[test]
fn a_mode_holds_twelve_bits() {
    assert_eq!(Mode::new(0o7777).map(Mode::bits), Some(0o7777));
    assert_eq!(Mode::new(0).map(Mode::bits), Some(0));
    assert_eq!(Mode::new(0o10000), None);
    assert_eq!(Mode::new(-1), None);
}

/// A stamp is a finite number of seconds, split into whole seconds and
/// nanoseconds, the form `utimensat(2)` takes.
#[test]
fn a_stamp_splits_seconds_and_refuses_what_is_not_finite() {
    let s = Stamp::from_seconds(1_500_000_000.25).unwrap();
    assert_eq!((s.secs(), s.nanos()), (1_500_000_000, 250_000_000));
    assert_eq!(Stamp::from_seconds(f64::NAN), None);
    assert_eq!(Stamp::from_seconds(f64::INFINITY), None);
}

/// Each change answers true on each platform, and leaves on the disk what its
/// primitive promises. Each platform works in a directory of its own.
#[test]
fn each_change_answers_true_and_lands_on_both_platforms() {
    crate::value::arena::with_test_region(|| {
        for backend in platforms() {
            let run = |op| run_on(&backend, op);
            let dir = ScratchDir::new("attrs-changes");
            let file = dir.join_str("file");
            std::fs::write(&file, "hello").unwrap();
            let soft = dir.join_str("soft");
            let hard = dir.join_str("hard");
            let changes = [
                FileOp::Chmod {
                    path: file.clone(),
                    mode: mode(0o640),
                },
                FileOp::Chown {
                    path: file.clone(),
                    owner: Owner {
                        uid: Some(euid()),
                        gid: None,
                    },
                    follow: true,
                },
                FileOp::Symlink {
                    target: file.clone(),
                    link: soft.clone(),
                },
                FileOp::Chown {
                    path: soft.clone(),
                    owner: Owner {
                        uid: None,
                        gid: Some(std::fs::symlink_metadata(&file).unwrap().gid()),
                    },
                    follow: false,
                },
                FileOp::Link {
                    from: file.clone(),
                    to: hard.clone(),
                },
                // A truncate sets the modification time, so it goes first.
                FileOp::Truncate {
                    path: file.clone(),
                    len: 2,
                },
                FileOp::SetTimes {
                    path: file.clone(),
                    accessed: stamp(1_000_000_000.0),
                    modified: stamp(1_500_000_000.25),
                },
                FileOp::Mkfifo {
                    path: dir.join_str("fifo"),
                    mode: mode(0o600),
                },
                FileOp::CreateNew {
                    path: dir.join_str("new"),
                    mode: mode(0o600),
                },
                FileOp::mkdir(dir.join_str("one"), false, mode(0o700)),
                FileOp::mkdir(dir.join_str("two/deep"), true, mode(0o700)),
            ];
            for op in changes {
                let kind = op.kind();
                assert_eq!(run(op), Ok(Answer::Bool(true)), "{kind:?}");
            }
            let meta = std::fs::metadata(&file).unwrap();
            assert_eq!(mode_of(&file), 0o640, "the chmod");
            assert_eq!(meta.uid(), euid(), "the chown");
            assert_eq!(std::fs::read_link(&soft).unwrap().to_str(), Some(&*file));
            assert_eq!(meta.nlink(), 2, "the hard link");
            assert_eq!(meta.atime(), 1_000_000_000, "the access time");
            assert_eq!(
                (meta.mtime(), meta.mtime_nsec()),
                (1_500_000_000, 250_000_000),
                "the modification time, to the nanosecond"
            );
            assert_eq!(meta.len(), 2, "the truncate");
            let fifo = std::fs::symlink_metadata(dir.join_str("fifo")).unwrap();
            assert!(fifo.file_type().is_fifo(), "the mkfifo");
            assert_eq!(mode_of(&dir.join_str("fifo")), 0o600);
            assert_eq!(std::fs::metadata(dir.join_str("new")).unwrap().len(), 0);
            assert_eq!(mode_of(&dir.join_str("new")), 0o600);
            for made in ["one", "two", "two/deep"] {
                assert_eq!(mode_of(&dir.join_str(made)), 0o700, "{made}: its mode");
            }
        }
    });
}

/// Each read answers what its primitive returns on each platform: a link's
/// text, a new temporary file or directory with its private mode, a
/// filesystem's struct, and an access probe's bool.
#[test]
fn each_read_answers_the_value_its_primitive_returns() {
    crate::value::arena::with_test_region(|| {
        for backend in platforms() {
            let run = |op| run_on(&backend, op);
            let dir = ScratchDir::new("attrs-reads");
            let file = dir.join_str("file");
            std::fs::write(&file, "hello").unwrap();
            std::os::unix::fs::symlink("../elsewhere", dir.join_str("soft")).unwrap();

            assert_eq!(
                run(FileOp::ReadLink {
                    path: dir.join_str("soft")
                }),
                Ok(Answer::Text("../elsewhere".to_string())),
                "a link's text, as it was written"
            );
            for (op, private) in [
                (
                    FileOp::MakeTemp {
                        root: dir.as_str().to_string(),
                    },
                    0o600,
                ),
                (
                    FileOp::MakeTempDir {
                        root: dir.as_str().to_string(),
                    },
                    0o700,
                ),
            ] {
                let kind = op.kind();
                match run(op) {
                    Ok(Answer::Text(made)) => {
                        assert!(made.starts_with(dir.as_str()), "{kind:?}: under its root");
                        assert_eq!(mode_of(&made), private, "{kind:?}: its mode");
                    }
                    other => panic!("{kind:?} answers its path, not {other:?}"),
                }
            }
            match run(FileOp::Statvfs {
                path: dir.as_str().to_string(),
            }) {
                Ok(Answer::Struct(fields)) => {
                    assert_eq!(fields.len(), 9, "every key is there: {fields:?}");
                    assert_ne!(fields["block-size"], "0");
                    assert_eq!(fields["readonly"], "false");
                }
                other => panic!("a statvfs answers a struct, not {other:?}"),
            }

            std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o640))
                .unwrap();
            let probe = |test| {
                run(FileOp::Probe {
                    path: file.clone(),
                    test,
                })
            };
            assert_eq!(probe(PathTest::Readable), Ok(Answer::Bool(true)));
            assert_eq!(probe(PathTest::Writable), Ok(Answer::Bool(true)));
            assert_eq!(probe(PathTest::Executable), Ok(Answer::Bool(false)));
            std::fs::set_permissions(&file, std::os::unix::fs::PermissionsExt::from_mode(0o750))
                .unwrap();
            assert_eq!(probe(PathTest::Executable), Ok(Answer::Bool(true)));
        }
    });
}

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
