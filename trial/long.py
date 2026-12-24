import sys
p='v2/crates/worldd/tests/edit_served/member_part.rs'; s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
if sys.argv[1]=='long':
    sub("""    while !done() {
        assert!(world_since(w, from) < Duration::from_secs(60));
        pass(w, Duration::from_secs(1));
    }
""","""    let mut heard = std::collections::BTreeSet::new();
    let mut hear = || {
        for ev in logged(w).iter().flat_map(|p| &p.effects).flat_map(|e| e.events.iter().flatten()) {
            let line = match ev.name.as_str() {
                "souls:member-waiting" => match (&ev.fields[&2], &ev.fields[&3]) {
                    (Value::Bytes(n), Value::Bytes(w)) => [n, w].map(|v| String::from_utf8_lossy(v).into_owned()).join(": "),
                    _ => continue,
                },
                "souls:carry-track" => format!("track {:?}", ev.fields[&3]),
                _ => continue,
            };
            if heard.insert(line.clone()) {
                println!("HEARD by {:?}: {line}", world_since(w, from));
            }
        }
    };
    while !done() {
        hear();
        assert!(world_since(w, from) < Duration::from_secs(400), "not in 400 s");
        pass(w, Duration::from_secs(1));
    }
    hear();
    println!("UNTIL after {:?}", world_since(w, from));
""")
    sub("Duration::from_secs(62)","Duration::from_secs(400)")
else:
    sub("""    for (tag, dz) in [("there", 0), ("south", 500), ("north", -500)] {""","""    'spots: for (tag, dx, dz) in [
        ("s400", 0, 400), ("s440", 0, 440), ("s470", 0, 470), ("s500", 0, 500), ("s530", 0, 530), ("s560", 0, 560), ("s600", 0, 600), ("s650", 0, 650),
        ("s500e64", 64, 500), ("s500w64", -64, 500), ("n440", 0, -440), ("n470", 0, -470), ("n530", 0, -530), ("n560", 0, -560), ("n600", 0, -600),
    ] {""")
    sub("(1_105, -612 + dz))]","(1_105 + dx, -612 + dz))]")
    sub("""            assert!(since <= Duration::from_secs(62), "{tag}: still held");
""","""            if since > Duration::from_secs(400) {
                println!("#9242 {tag}: STILL HELD after {since:?}, named {said:?}, the body at {:?}", body_at(&y.w, body_of(&y.w, y.w.souls[2])));
                continue 'spots;
            }
""")
    sub("""        assert!(
            said.is_some_and(|t| t <= Duration::from_secs(12)),
            "{tag}: named {said:?}"
        );
""","")
open(p,'w').write(s)
