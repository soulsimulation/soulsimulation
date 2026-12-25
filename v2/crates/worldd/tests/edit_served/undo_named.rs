//! #10541: an undo that names its edit takes back that one, wherever it is among those kept, and no other: not one from
//! the creator's other window that is newer, nor, when it is sent twice, the one before.
use super::*;
use replica::edit::kept::{Edit as Kept, State};

/// The creator's kept edits in an answer frame, newest first.
fn kept_in(v: &Value) -> Vec<Kept> {
    let Value::Map(f) = v else { panic!("a frame") };
    let Some(Value::Map(a)) = f.get(&2) else {
        panic!("an answer")
    };
    let Some(Value::Array(edits)) = a.get(&4) else {
        panic!("the kept edits, not {a:?}")
    };
    let edits = edits.iter().map(|e| Kept::read(e).expect("an edit"));
    edits.collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_undo_that_names_its_edit_takes_that_one_back_and_no_other() {
    let d = scratch("undo-named");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-40, 30));
    let (id, creator) = creator(0xc4);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 60);
    // The creator's two windows, each signed in for itself.
    let (url, tokens) = gateway(&socket, &[creator, creator]).await;
    let mut windows = [
        sign_in(&url, &tokens[0]).await,
        sign_in(&url, &tokens[1]).await,
    ];
    let (mut sequence, mut version) = (0, 0);
    let mut ask = async |window: usize, asked: Asked| {
        loop {
            sequence += 1;
            let ws = &mut windows[window];
            put(ws, asked_intent(&w, creator, sequence, version, &asked)).await;
            let v = next(ws).await;
            let got = read_answer(&v);
            version = version.max(got.version);
            if got.reason != "edit.stale" {
                return (got, v);
            }
        }
    };
    let step = |s: &str| Some(("town".to_owned(), s.to_owned()));
    let done = |got: &Got| (got.kind, got.reason.clone()) == (1, String::new());
    let refused = |got: &Got, reason: &str| (got.kind, got.reason.as_str()) == (2, reason);

    // Two steps of a build from one window, then an edit from the other.
    for (window, x, step) in [(0, -30, step("a")), (0, -27, step("b")), (1, -25, None)] {
        let ops = vec![wall(&w, x * M, 30 * M)];
        let (got, _) = ask(window, Asked::Batch(ops, step)).await;
        assert!(done(&got), "a wall: {got:?}");
    }
    let list = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let steps: Vec<_> = list.iter().map(|e| e.step.clone()).collect();
    assert_eq!(steps, [None, step("b"), step("a")]);
    let [other, b, a] = [0, 1, 2].map(|k| list[k].first);

    // The build's window takes its first step back: the other window's edit is newer, and so is its second; both stand.
    let (got, _) = ask(0, Asked::UndoOf(a)).await;
    assert!(done(&got), "{got:?}");
    let now = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let states: Vec<_> = now.iter().map(|e| e.state).collect();
    assert_eq!(states, [State::Undone, State::Made, State::Made]);
    assert_eq!([now[1].first, now[2].first], [other, b]);
    let (got, _) = ask(0, Asked::RedoOf(now[0].first)).await;
    assert!(done(&got), "{got:?}");
    let a = kept_in(&ask(0, Asked::Kept(None)).await.1)[0].first;

    // Sent twice, as after an answer that never came: one is taken back, the second refused.
    let (got, _) = ask(1, Asked::UndoOf(other)).await;
    assert!(done(&got), "{got:?}");
    let (got, _) = ask(1, Asked::UndoOf(other)).await;
    assert!(refused(&got, "undo.not-kept"), "{got:?}");
    let now = kept_in(&ask(0, Asked::Kept(None)).await.1);
    let states: Vec<_> = now.iter().map(|e| e.state).collect();
    assert_eq!(states, [State::Undone, State::Made, State::Made]);
    assert_eq!([now[1].first, now[2].first], [a, b], "the build stands");

    // A redo names the undone one the same way.
    let (got, _) = ask(1, Asked::RedoOf(b)).await;
    assert!(refused(&got, "undo.not-kept"), "{got:?}");
    let (got, _) = ask(1, Asked::RedoOf(now[0].first)).await;
    assert!(done(&got), "{got:?}");

    // And all of it goes, each by its name, to the last.
    for left in (0..3).rev() {
        let list = kept_in(&ask(0, Asked::Kept(None)).await.1);
        let next = list.iter().find(|e| e.state != State::Undone).unwrap();
        let (got, _) = ask(0, Asked::UndoOf(next.first)).await;
        assert!(done(&got), "{left} left: {got:?}");
    }
    let (got, _) = ask(0, Asked::UndoOf(a)).await;
    assert!(refused(&got, "undo.nothing"), "{got:?}");
}
