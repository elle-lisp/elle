// audited: 2026-12-29
// A runtime the shared helpers boot hydrates an image, whatever a child `elle` has stored since.
// tests/common/overview.md
//
// The trap: a boot that finds no image still answers correctly, and only
// slower, so the boot source is the one thing to assert. The counter-factual: a
// helper that boots under the process-wide policy shares a directory with the
// child, whose store evicts the image this binary stored.

use elle::image::boot::BootSource;

#[test]
fn a_child_elle_never_evicts_the_image_the_helpers_boot_from() {
    drop(crate::common::setup());

    let dir = crate::common::ScratchDir::new("boot-cache");
    let script = dir.join("one.lisp");
    std::fs::write(&script, "(+ 1 2)\n").expect("write the script");
    let child = std::process::Command::new(env!("CARGO_BIN_EXE_elle"))
        .arg(&script)
        .output()
        .expect("run elle");
    assert!(
        child.status.success(),
        "the child failed: {}",
        String::from_utf8_lossy(&child.stderr)
    );

    assert_eq!(
        crate::common::setup().boot_source(),
        BootSource::Image,
        "the helpers compiled the standard library again after a child stored its image"
    );
}
