//! Which mouse buttons are held, as the widgets have heard of them, and whether
//! the last press also brought its window forward.

use std::cell::Cell;

thread_local! {
    static HELD: Cell<u32> = const { Cell::new(0) };
    static RAISED: Cell<bool> = const { Cell::new(false) };
}

/// Whether the press last queued was also the one that brought its window
/// forward.
pub fn press_raised_window() -> bool {
    RAISED.get()
}

/// Says so of the press being queued; tests use it as Windows' messages do.
pub fn set_press_raised_window(raised: bool) {
    RAISED.set(raised);
}

/// Whether any mouse button is held.
pub fn any_held() -> bool {
    HELD.get() != 0
}

/// Notes that a button, numbered from 0 to 31, went down or came up.
pub fn set_held(button: u8, held: bool) {
    let bit = 1u32 << (button & 31);
    HELD.set(if held {
        HELD.get() | bit
    } else {
        HELD.get() & !bit
    });
}

/// Forgets every held button, as when the window loses the keys.
pub fn forget() {
    HELD.set(0);
}

/// Forgets every held button once Windows says that none is. The release that
/// ends a drag of a file, or one over a system dialog, never reaches a window
/// of Cove's. One that is still to be read does: a page let go of in mid-drag
/// would stop dead if its button were forgotten before.
pub fn ask_windows() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON, VK_XBUTTON1, VK_XBUTTON2,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetQueueStatus, QS_MOUSEBUTTON};
    // SAFETY: takes a number. The top bit says whether the button is down.
    let down = |key: u16| unsafe { GetAsyncKeyState(key.into()) } < 0;
    if any_held()
        && ![VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2]
            .into_iter()
            .any(down)
        // SAFETY: takes a number. The upper half says what waits to be read.
        && unsafe { GetQueueStatus(QS_MOUSEBUTTON) } >> 16 == 0
    {
        forget();
    }
}
