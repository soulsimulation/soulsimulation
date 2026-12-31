//! A weather rule's module by hand (#10895), as a compiler would write one: a page of memory, `input` at 0, `output` at
//! 8192 (behind the longest input, an act's) where a day's twelve kinds stand from the start, and `run`, which may set
//! `output`, global 1, to where else its words stand.

/// Answers the kinds that stand there: `i64.const 1`.
pub const ANSWERS: &[u8] = &[0x42, 1];
/// Never ends: a loop that goes to its own start.
pub const LOOPS: &[u8] = &[0x03, 0x40, 0x0c, 0, 0x0b, 0x42, 1];

fn leb(mut n: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while n > 0x7f {
        out.push((n & 0x7f) as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
    out
}

fn section(id: u8, content: &[u8]) -> Vec<u8> {
    let parts: [&[u8]; 3] = [&[id], &leb(content.len()), content];
    parts.concat()
}

/// The module that writes `kinds` for every day and runs `body`.
pub fn module(kinds: [i64; 12], body: &[u8]) -> Vec<u8> {
    let name = |n: &str| {
        let parts: [&[u8]; 2] = [&[n.len() as u8], n.as_bytes()];
        parts.concat()
    };
    let exports: [&[u8]; 9] = [
        &[4],
        &name("memory"),
        &[2, 0],
        &name("input"),
        &[3, 0],
        &name("output"),
        &[3, 1],
        &name("run"),
        &[0, 0],
    ];
    let code: [&[u8]; 3] = [&[0], body, &[0x0b]];
    let code = code.concat();
    let words: Vec<u8> = (std::iter::once(12).chain(kinds))
        .flat_map(i64::to_le_bytes)
        .collect();
    let (code_length, words_length) = (leb(code.len()), leb(words.len()));
    let codes: [&[u8]; 3] = [&[1], &code_length, &code];
    let data: [&[u8]; 3] = [&[1, 0, 0x41, 0x80, 0xc0, 0, 0x0b], &words_length, &words];
    [
        b"\0asm\x01\0\0\0".to_vec(),
        section(1, &[1, 0x60, 1, 0x7f, 1, 0x7e]),
        section(3, &[1, 0]),
        section(5, &[1, 0, 1]),
        section(
            6,
            &[
                2, 0x7f, 0, 0x41, 0, 0x0b, 0x7f, 1, 0x41, 0x80, 0xc0, 0, 0x0b,
            ],
        ),
        section(7, &exports.concat()),
        section(10, &codes.concat()),
        section(11, &data.concat()),
    ]
    .concat()
}
