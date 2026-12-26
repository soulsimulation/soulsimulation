//! #6395: what a world's clock says never holds it up, and nothing it said is lost in silence. The test runs itself
//! again as a child whose stderr is a pipe nobody reads until the clock has said everything, as a log on a disk that
//! does not answer.

use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use sim::said::{self, QUEUED, To};

const CHILD: &str = "SIM_SAID_CHILD";

fn line(k: usize) -> String {
    format!(
        "line {k} of what the clock says, long enough that a pipe holds only some hundreds of them"
    )
}

fn child(test: &str) -> Child {
    Command::new(std::env::current_exe().expect("this test's binary"))
        .args(["--exact", test, "--nocapture", "--test-threads", "1"])
        .env(CHILD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child runs")
}

/// Says `n` lines on a thread marked as the clock, tells the parent so, and waits until it reads.
fn clock_says(n: usize) {
    let clock = std::thread::spawn(move || {
        sim::commit::mark_clock_thread();
        (0..n).for_each(|k| said::line(To::Err, line(k)));
    });
    clock.join().expect("the clock says it all");
    println!("\nall said");
    let mut go = String::new();
    std::io::stdin()
        .read_line(&mut go)
        .expect("the parent's word");
}

/// The child's stderr, read from when it has said everything.
fn read_late(mut c: Child) -> (String, Option<i32>) {
    let mut out = BufReader::new(c.stdout.take().expect("its stdout")).lines();
    // The clock said it all while nothing was read: a clock that waited would never tell.
    assert!(
        out.by_ref().map_while(Result::ok).any(|l| l == "all said"),
        "the clock said everything while nothing was read"
    );
    drop(c.stdin.take());
    let mut err = String::new();
    let mut from = c.stderr.take().expect("its stderr");
    from.read_to_string(&mut err).expect("its stderr reads");
    let code = c.wait().expect("the child ends").code();
    (err, code)
}

#[test]
fn i6395_the_clock_never_waits_for_a_log_nobody_reads_and_lost_lines_are_counted_in_their_place() {
    let n = 2 * QUEUED;
    if std::env::var_os(CHILD).is_some() {
        clock_says(n);
        said::flush(Duration::from_secs(20));
        said::line(To::Err, "the end".into());
        return;
    }
    let (err, _) = read_late(child(
        "i6395_the_clock_never_waits_for_a_log_nobody_reads_and_lost_lines_are_counted_in_their_place",
    ));
    let (mut next, mut lost) = (0, 0);
    for l in err.lines() {
        if let Some(rest) = l.strip_prefix("worldd: said.lost: ") {
            let k: usize = rest.split(' ').next().unwrap().parse().expect("a count");
            (next, lost) = (next + k, lost + k);
        } else if l.starts_with("line ") {
            assert_eq!(l, line(next), "in order, whole, and the lost ones counted");
            next += 1;
        }
    }
    assert_eq!(next, n, "every line is there or counted");
    assert!(lost > 0, "more was said than the queue and the pipe hold");
    assert!(err.trim_end().ends_with("the end"), "said after the wait");
}

#[test]
fn i6395_an_end_waits_for_what_the_clock_said() {
    let n = QUEUED / 2;
    if std::env::var_os(CHILD).is_some() {
        clock_says(n);
        said::exit(7, vec![(To::Err, "the last words".into())]);
    }
    let (err, code) = read_late(child("i6395_an_end_waits_for_what_the_clock_said"));
    let mut want: Vec<String> = (0..n).map(line).collect();
    want.push("the last words".into());
    let had: Vec<&str> = err.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(had, want);
    assert_eq!(code, Some(7));
}
