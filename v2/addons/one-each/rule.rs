//! One each (#11558): a Soul that holds something takes nothing more into its hands, whether it reaches for it or is handed
//! it, and hears why. It may still use what it holds, put it down and leave; nothing else is refused.
//!
//! The world calls `run` once for each act a Soul asks for, when the engine itself has nothing against it, with five rows
//! at `input`. Each is a count and that many words, all little-endian i64. The first has fourteen numbers: how many things
//! the act puts into the Soul's hands; the local day's number since 1 Jan 1970, its weekday (1 Monday to 7 Sunday), its
//! year, month and day; the minutes since local midnight; the weather (0 clear, 1 cloudy, 2 rain, 3 wind, 4 fog, 5 storm);
//! where the body stands, millimetres along x, y (up) and z; how many things its hands hold; the number of its body; and the
//! world's seed. The other four are texts, a word for each byte, at most 120: the act's name (`take`; `accept` for a thing
//! somebody hands over), the thing's kind (`eden:apple`), the thing's id, and the id of what the body stands or sits on.
//!
//! The rule answers 0 when it has nothing against the act. Or 1, with the words the Soul is refused with at `output`: a
//! count, then a word for each byte.
#![no_std]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

/// The most words the world writes: the numbers and the four texts, each with its count.
const TOLD: usize = 15 + 4 * 121;
/// The most bytes of a refusal: the world passes on 400 characters.
const SAID: usize = 400;

#[unsafe(export_name = "input")]
pub static mut INPUT: [i64; TOLD] = [0; TOLD];
#[unsafe(export_name = "output")]
pub static mut OUTPUT: [i64; 1 + SAID] = [0; 1 + SAID];

/// An act a Soul asks for: its numbers, and its texts by their bytes.
pub struct Act<'a> {
    pub numbers: &'a [i64],
    pub name: &'a [i64],
    pub kind: &'a [i64],
    pub thing: &'a [i64],
    pub on: &'a [i64],
}

/// Which of its numbers these are.
const COMES: usize = 0;
const HANDS: usize = 11;

/// Whether the bytes `row` are `text`.
fn is(row: &[i64], text: &str) -> bool {
    row.len() == text.len()
        && row
            .iter()
            .zip(text.bytes())
            .all(|(a, b)| *a == i64::from(b))
}

/// What this act is refused with, or none when nothing is against it: change this one.
fn against(act: &Act) -> Option<&'static str> {
    if act.numbers[COMES] == 0 || act.numbers[HANDS] == 0 {
        return None;
    }
    if is(act.name, "accept") {
        return Some("One each: put down what you hold, then say yes again.");
    }
    Some("One each: put down what you hold first.")
}

/// The first row of `input`, and what comes after it.
fn row(input: &[i64]) -> (&[i64], &[i64]) {
    input[1..].split_at(input[0] as usize)
}

#[unsafe(no_mangle)]
pub extern "C" fn run(_bytes: i32) -> i64 {
    // SAFETY: the world writes the input before the call and reads the output after it; nothing else touches them.
    let (input, output) = unsafe { (&*(&raw const INPUT), &mut *(&raw mut OUTPUT)) };
    let (numbers, rest) = row(input);
    let (name, rest) = row(rest);
    let (kind, rest) = row(rest);
    let (thing, rest) = row(rest);
    let (on, _) = row(rest);
    let act = Act {
        numbers,
        name,
        kind,
        thing,
        on,
    };
    let Some(words) = against(&act) else {
        return 0;
    };
    output[0] = words.len().min(SAID) as i64;
    for (to, byte) in output[1..].iter_mut().zip(words.bytes()) {
        *to = i64::from(byte);
    }
    1
}
