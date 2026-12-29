//! How much memory this PC has.

/// The memory installed, as Windows reports it.
pub fn installed() -> Option<usize> {
    prev_windows::system::memory().map(|bytes| usize::try_from(bytes).unwrap_or(usize::MAX))
}
