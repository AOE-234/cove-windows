//! Whether a touchpad pinch zooms what is under the pointer.
//!
//! A pinch goes on to the application as a scroll with Ctrl held, which it
//! zooms with. Over a list or a slider that scroll would move it, so the
//! application says when the pointer is over something a pinch zooms, and
//! only then is the scroll sent.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static ZOOMS: AtomicBool = AtomicBool::new(false);
/// The pointer position `ZOOMS` was last said of, as the bits of its x and y.
static ZOOMS_AT: AtomicU64 = AtomicU64::new(0);


/// Says whether the pointer, moved to `at` in its window, is over something a
/// pinch zooms. Two pages side by side each hear the same move: the one the
/// pointer is not over cannot take back what the other just said of it.
pub fn set_zooms_at([x, y]: [f32; 2], zooms: bool) {
    let at = u64::from(x.to_bits()) << 32 | u64::from(y.to_bits());
    let moved = ZOOMS_AT.swap(at, Ordering::Relaxed) != at;
    if zooms || moved {
        ZOOMS.store(zooms, Ordering::Relaxed);
    }
}

/// The pointer left the window, or its last position no longer counts.
pub fn clear_zooms() {
    ZOOMS.store(false, Ordering::Relaxed);
}

/// Whether the pointer is over something a pinch zooms.
pub fn zooms() -> bool {
    ZOOMS.load(Ordering::Relaxed)
}
