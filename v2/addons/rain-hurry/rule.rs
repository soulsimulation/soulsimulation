//! A world's own pace (#11543): a Soul hurries through the rain and hurries more through a storm, unless it carries
//! something; in any other weather it goes as ever.
//!
//! The world calls `run` once for each act of a Soul's that starts with a walk, with the walk at `input`: a count of
//! fourteen little-endian i64 words, then the gait (1 walk, 2 jog, 3 run); the local day's number since 1 Jan 1970, its
//! weekday (1 Monday to 7 Sunday), its year, month and day; the minutes since local midnight; the weather (0 clear,
//! 1 cloudy, 2 rain, 3 wind, 4 fog, 5 storm, 6 snow); where the body stands, millimetres along x, y (up) and z; how many things
//! its hands hold; the number of its body; and the world's seed. The rule answers 0 to leave the walk to the world's own
//! pace, or that pace in per cent, 50 to 200. What it answers holds until the act ends.
#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// A walk that starts, as the world tells it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Walk {
    count: i64,
    gait: i64,
    day: i64,
    weekday: i64,
    date: [i64; 3],
    minute: i64,
    weather: i64,
    at: [i64; 3],
    hands: i64,
    body: i64,
    seed: i64,
}

#[unsafe(export_name = "input")]
pub static mut INPUT: Walk = Walk {
    count: 0,
    gait: 0,
    day: 0,
    weekday: 0,
    date: [0; 3],
    minute: 0,
    weather: 0,
    at: [0; 3],
    hands: 0,
    body: 0,
    seed: 0,
};

const RAIN: i64 = 2;
const STORM: i64 = 5;

/// How fast this walk goes, per cent of the world's own pace, or none for that itself: change this one.
fn pace(walk: Walk) -> Option<i64> {
    match walk.weather {
        _ if walk.hands > 0 => None,
        RAIN => Some(130),
        STORM => Some(160),
        _ => None,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn run(_bytes: i32) -> i64 {
    // SAFETY: the world writes the input before the call; nothing else touches it.
    pace(unsafe { (&raw const INPUT).read() }).unwrap_or(0)
}
