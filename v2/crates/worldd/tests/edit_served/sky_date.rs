//! The date a world's sky is drawn on (`replica::sky::F_SKY_DATE`, 88 on the world's own node) is there after a start.
//! The seats of a ride that moves them keep their courses under the same number on the ride (`replica::schedule::F_SEAT_COURSES`).
//! Main before this read those on the world's node too, and each start put an empty map in the date's place.

use super::*;
use replica::sky::{F_PALETTE, F_SKY_DATE, Presentation, int};

/// The root's date as the served world's log has it: the field, and what it is read as.
fn date(w: &Seeded) -> (Option<Value>, Option<[i64; 2]>) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let f = t.node(t.root()).unwrap().fields().clone();
    (f.get(&F_SKY_DATE).cloned(), Presentation::read(&f).date)
}

fn on_root(w: &Seeded, field: u64, to: Value) -> Op {
    Op::Set {
        node: Ref::Node(w.root),
        field,
        to,
    }
}

/// A world seeded with a date keeps it, and so does one whose creator set it, through a start each. A date an earlier
/// start emptied reads as none, and its creator sets it again. An edit answered after a start is what says that the
/// start's own first tick is over.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_keeps_the_date_a_worlds_sky_is_drawn_on() {
    let text = testworld::generate(1, 0).unwrap().text;
    let text = text.replacen('{', r#"{"sky": {"calendar": "06-05"},"#, 1);
    let d = scratch("sky-date");
    let w = seed(&d, &text, 1, (-40, 30));
    let bucket = d.join("bucket");
    let (c, creator) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let palette = |p: &str| on_root(&w, F_PALETTE, Value::Text(Name::new(p).unwrap()));
    let month_day = |m, d| Value::Array(vec![int(m), int(d)]);

    let seeded = import_eden::load(&text).expect("the facts load").tree;
    let root = seeded.node(seeded.root()).unwrap().fields();
    assert_eq!(Presentation::read(root).date, Some([6, 5]), "as seeded");
    let (mut sequence, mut planned) = (0, 0);
    let starts: [(Vec<Op>, [i64; 2]); 2] = [
        (
            vec![
                palette("souls:eden-summer"),
                on_root(&w, F_SKY_DATE, Value::Map(BTreeMap::new())),
                on_root(&w, F_SKY_DATE, month_day(7, 1)),
            ],
            [6, 5],
        ),
        (vec![palette("souls:eden-winter")], [7, 1]),
    ];
    for (ops, kept) in starts {
        let s = serve(&w, &socket, &bucket);
        s.line("listening ", 60);
        let (url, tokens) = gateway(&socket, &[creator]).await;
        let mut ws = sign_in(&url, &tokens[0]).await;
        for (n, op) in ops.into_iter().enumerate() {
            sequence += 1;
            let (got, _) = send(&mut ws, edit_intent(&w, creator, sequence, planned, op)).await;
            assert_eq!(got.kind, 1, "{got:?}");
            planned = got.version;
            let (field, read) = date(&w);
            println!("the sky's date after edit {n} of this start: {field:?}, read as {read:?}");
            let want = [Some(kept), None, Some([7, 1])][n];
            assert_eq!(read, want, "after edit {n} of this start: {field:?}");
        }
        drop(ws);
        drop(s);
    }
    let _ = std::fs::remove_dir_all(&d);
}
