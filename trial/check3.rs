
/// A blank line is refused in every way of saying, and nothing of it is kept.
#[test]
fn n12_a_blank_line_is_not_said() {
    let act = Id::new(Scope([0x5a; 16]), 1).unwrap();
    let r = run_with("n12", |built| {
        let (b0, b1, lamp) = (built.pairs[0].0, built.pairs[1].0, built.pairs[0].1);
        let tree = built.replica.tree();
        let node = |id| tree.node(tree.handle(id).unwrap()).unwrap();
        let (kind, room) = (node(lamp).kind().clone(), node(b0).parent().unwrap());
        let create = Change::Create {
            node: act,
            kind,
            pose: Pose {
                frame: Frame { node: room, slot: None },
                position: Vec3::new(0, 0, 0),
                orientation: Quat::IDENTITY,
                support: Support::Surface { surface: room, height: 0 },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let member = |k, body| Change::Link {
            link: Id::new(Scope([0x5a; 16]), k).unwrap(),
            ty: n("souls:member"),
            ends: [body, act],
            owner: End::Second,
            audience: Audience::Everyone,
        };
        let part = built.part(vec![(room, create), (act, member(2, b0)), (act, member(3, b1))]);
        built.replica.apply(&part).expect("the activity applies");
    });
    let (b0, b1) = (r.pairs[0].0, r.pairs[1].0);
    let ways = [("eden:say", None), ("eden:shout", None), ("eden:whisper", Some(b1)), ("eden:say", Some(act))];
    let (mut sequence, mut taken) = (0, Vec::new());
    for blank in ["", " ", "   ", "\n", " \n\t \r\n "] {
        for (verb, target) in ways {
            sequence += 1;
            let (k, a) = kind(&send(&r.world, &intent(b0, verb, target, sequence, &[(1, words(blank))])));
            if k != 2 {
                taken.push(format!("{verb} {target:?} {blank:?}: {a}"));
            }
        }
    }
    assert!(taken.is_empty(), "N12 taken though blank: {taken:#?}");
    let lines = ["hi", "  hi  ", ".", "\u{1f44b}", "two\nlines"];
    for line in lines {
        for (verb, target) in ways {
            sequence += 1;
            let (k, a) = kind(&send(&r.world, &intent(b0, verb, target, sequence, &[(1, words(line))])));
            assert_eq!(k, 1, "N12 {verb} {line:?} is said as before, not {a}");
        }
    }
    let (_, _) = r.end(|store, said| {
        assert_eq!(said.len(), lines.len() * ways.len(), "N12 only the real lines are said");
        assert_eq!(store.written_by(&[b0].into()).len(), said.len(), "N12 no words of a blank line are kept");
        for (i, s) in said.iter().enumerate() {
            let line = lines[i / ways.len()];
            let who = [b1, act, b0];
            assert_eq!(store.read(s.words, &who).unwrap(), line.as_bytes(), "N12 words as sent, spaces included");
        }
    });
}

/// What a Soul writes about itself is taken as today, empty too.
#[test]
fn n12_an_empty_description_is_taken() {
    let r = run("n12b");
    let b0 = r.pairs[0].0;
    for (i, (name, about)) in [("Oriel", "keeps the lamps"), ("Oriel", ""), ("Oriel", "  ")].into_iter().enumerate() {
        let (k, a) = kind(&send(&r.world, &intent(b0, "eden:describe", None, i as u64 + 1, &[(1, words(name)), (2, words(about))])));
        assert_eq!(k, 1, "N12 describe {about:?} is taken, not {a}");
    }
    r.end(|_, _| {});
}
