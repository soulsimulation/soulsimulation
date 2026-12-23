//! Probe: a creator's edit that removes the body of a Soul.
use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn a_creator_removes_the_body_of_a_soul() {
    let d = scratch("body-removed");
    let w = seed(&d, &testworld::generate(1, 0).unwrap().text, 1, (-40, 30));
    let (id, creator) = creator(0xc3);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 60);
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    // (a seeded world's Soul is its own body)
    let body = w.souls[0];
    let batch = Asked::Batch(
        vec![Op::Remove {
            node: Ref::Node(body),
        }],
        None,
    );
    let first = send(&mut ws, asked_intent(&w, creator, 1, 0, &Asked::Undo))
        .await
        .0;
    let (copy, _) = served_copy(&w);
    let kind = |r: &replica::apply::Replica| {
        let t = r.tree();
        let n = t.handle(body).and_then(|h| t.node(h))?;
        Some(n.kind().as_str().to_owned())
    };
    println!("PROBE the body before: {:?}", kind(&copy));
    let souls: Vec<_> = w
        .souls
        .iter()
        .map(|s| copy.tree().handle(*s).is_some())
        .collect();
    println!("PROBE the Souls' nodes there: {souls:?}");
    let got = send(&mut ws, asked_intent(&w, creator, 2, first.version, &batch))
        .await
        .0;
    println!("PROBE a creator removes a Soul's body: {got:?}");
    let (copy, _) = served_copy(&w);
    println!("PROBE there after: {}", copy.tree().handle(body).is_some());
}
