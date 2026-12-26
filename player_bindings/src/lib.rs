//! Single-request buffers owned by Rust, one per calling thread or Wasm instance.
//! The host never passes a pointer back into Rust. See `include/spotify_player.h`.
use spotify_player_core::protocol::{handle, MAX_FRAME};
use std::{cell::RefCell, ptr};

enum Frame {
    Empty,
    Input(Vec<u8>),
    Output(Vec<u8>),
}

thread_local! {
    static FRAME: RefCell<Frame> = const { RefCell::new(Frame::Empty) };
}

/// Allocate a bounded, initialized request buffer. Invalidates previous pointers.
#[expect(unsafe_code, reason = "unique versioned C export name")]
#[unsafe(no_mangle)]
pub extern "C" fn spotify_player_v1_prepare(len: usize) -> *mut u8 {
    FRAME.with_borrow_mut(|frame| {
        *frame = Frame::Empty;
        if len == 0 || len > MAX_FRAME {
            return ptr::null_mut();
        }
        let mut input = vec![0; len];
        let address = input.as_mut_ptr();
        *frame = Frame::Input(input);
        address
    })
}

/// Consume the prepared input once. Zero means no response is available.
#[expect(unsafe_code, reason = "unique versioned C export name")]
#[unsafe(no_mangle)]
pub extern "C" fn spotify_player_v1_run() -> usize {
    FRAME.with_borrow_mut(|frame| {
        let Frame::Input(input) = std::mem::replace(frame, Frame::Empty) else {
            return 0;
        };
        let Ok(output) = serde_json::to_vec(&handle(&input)) else {
            return 0;
        };
        let n = output.len();
        *frame = Frame::Output(output);
        n
    })
}

/// The host must copy exactly the byte count returned by the last successful run.
#[expect(unsafe_code, reason = "unique versioned C export name")]
#[unsafe(no_mangle)]
pub extern "C" fn spotify_player_v1_output() -> *const u8 {
    FRAME.with_borrow(|frame| match frame {
        Frame::Output(data) => data.as_ptr(),
        _ => ptr::null(),
    })
}

/// Release any pending request or response on this thread. Safe to repeat.
#[expect(unsafe_code, reason = "unique versioned C export name")]
#[unsafe(no_mangle)]
pub extern "C" fn spotify_player_v1_clear() {
    FRAME.set(Frame::Empty);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_machine_rejects_missing_oversize_and_repeated_inputs() {
        assert_eq!(spotify_player_v1_run(), 0);
        assert!(spotify_player_v1_prepare(0).is_null());
        assert!(spotify_player_v1_prepare(MAX_FRAME + 1).is_null());
        assert!(!spotify_player_v1_prepare(4).is_null());
        assert!(spotify_player_v1_output().is_null());
        assert!(spotify_player_v1_run() > 0);
        assert!(!spotify_player_v1_output().is_null());
        assert_eq!(spotify_player_v1_run(), 0);
        assert!(spotify_player_v1_output().is_null());
        spotify_player_v1_clear();
        spotify_player_v1_clear();
    }

    #[test]
    fn requests_are_isolated_by_thread() {
        assert!(!spotify_player_v1_prepare(1).is_null());
        std::thread::spawn(|| {
            assert_eq!(spotify_player_v1_run(), 0);
            spotify_player_v1_clear();
        })
        .join()
        .unwrap();
        assert!(spotify_player_v1_run() > 0);
        spotify_player_v1_clear();
        assert!(spotify_player_v1_output().is_null());
    }
}
