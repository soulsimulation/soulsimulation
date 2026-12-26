//! A world's own weather: the weather of a list its host keeps in a file, a line for each day.
//!
//! The world calls `run` once for each day, with the day at `input`: a count of six little-endian i64 words, then the
//! day's number since 1 Jan 1970, its weekday (1 Monday to 7 Sunday), its year, month and day, and the world's seed. The
//! rule answers 0 to leave the day to the world's own weather, or 1 with twelve kinds at `output`, one for each two
//! hours from midnight: 0 clear, 1 cloudy, 2 rain, 3 wind, 4 fog, 5 storm.
#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// The kind of weather the host's file names for a day.
    fn read_line(day: i64) -> i64;
}

const CLEAR: i64 = 0;

#[unsafe(export_name = "input")]
pub static mut INPUT: [i64; 7] = [0; 7];

#[unsafe(export_name = "output")]
pub static mut OUTPUT: [i64; 13] = [0; 13];

/// The weather of a day, by the two hours: change this one.
fn weather(_weekday: i64, [_year, _month, day]: [i64; 3], _seed: i64) -> Option<[i64; 12]> {
    let mut hours = [CLEAR; 12];
    // SAFETY: the host answers with a number.
    hours[18 / 2] = unsafe { read_line(day) };
    Some(hours)
}

#[unsafe(no_mangle)]
pub extern "C" fn run(_bytes: i32) -> i64 {
    // SAFETY: the world writes the input before the call; nothing else touches it.
    let [_, _, weekday, year, month, day, seed] = unsafe { (&raw const INPUT).read() };
    let Some(kinds) = weather(weekday, [year, month, day], seed) else {
        return 0;
    };
    // SAFETY: the world reads the output after the call; nothing else touches it.
    let out = unsafe { &mut *(&raw mut OUTPUT) };
    out[0] = 12;
    out[1..].copy_from_slice(&kinds);
    1
}
