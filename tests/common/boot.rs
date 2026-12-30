// audited: 2026-12-29
//! The boot-image policy of the shared helpers: a warm cache of this test binary's own, filled before a helper runs a program.
//!
//! tests/common/overview.md
//! docs/impl/image/boot.md

use elle::image::boot::BootImage;
use elle::runtime::Runtime;
use std::path::Path;
use std::sync::LazyLock;

/// The policy, once one boot under it has stored the image. Every other helper
/// waits for that boot, so a cold cache costs the process one compile, and no
/// program a helper runs has declared a signal yet.
static STORED: LazyLock<BootImage> = LazyLock::new(|| {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("boot")
        .join(env!("CARGO_CRATE_NAME"));
    let image = BootImage::Dir(dir);
    drop(Runtime::with_boot_image(image.clone()));
    image
});

/// The policy a shared helper boots a runtime with the standard library under.
pub(super) fn boot_image() -> BootImage {
    STORED.clone()
}
