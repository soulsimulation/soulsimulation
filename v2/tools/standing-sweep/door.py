from pathlib import Path
p=Path('v2/crates/worldd/tests/eden.rs')
s=p.read_text()
a=s.index('fn i8451_a_band_leader')
s=s[:a]+s[a:].replace('for preset in [Some("dark-blue"), None] {','for preset in [Some("dark-blue"), None, Some("small")] {',1).replace('"height":1700,"hover":0}}]}}"#,\n                "66".repeat(32)','"height":1700,"hover":0}},{{"preset":"small","hash":"{}","size":"small","height":1450,"hover":0}}]}}"#,\n                "66".repeat(32), "77".repeat(32)',1)
assert 'Some("small")' in s[a:] and '"size":"small"' in s[a:]
b=s.index('        drop(served);',a)
s=s[:b]+'''        let return_to_door = |s: &mut Client| s.act(
            "eden:walk",
            Some(ground),
            BTreeMap::from([(
                1,
                Value::Array(vec![um_of(born.0), um_of(0.0), um_of(born.1)]),
            )]),
        );
        let at_door = || last_poses(&dir).values().any(|p| p.frame.node == ground &&
            (p.position.x - um(born.0)).abs() < 500_000 &&
            (p.position.z - um(born.1)).abs() < 500_000);
        for k in [1_u64, 2] {
            let joined = soul.act("eden:join_player", Some(stand), args(&[("place", Value::Uint(k))]));
            let stood = last_frames(&dir).values().any(|f| *f == (stand, Some(k)));
            let left_role = joined.clone().and_then(|_| soul.act("eden:leave_player", Some(stand), BTreeMap::new()));
            let rose = left_role.clone().and_then(|_| soul.act("eden:rise",None,BTreeMap::new()));
            let back = return_to_door(&mut soul);
            let door = at_door();
            println!("BAND {who} slot {k} joined {joined:?} stood {stood} left {left_role:?} rose {rose:?} back {back:?} door {door}");
            if who == "small" && k == 2 {
                assert_eq!(joined.as_ref().unwrap_err(),"place-no-stand-point");
                assert!(!stood && door);
            } else if joined.is_err() || !stood || left_role.is_err() || rose.is_err() || back.is_err() || !door {
                wrong.push(format!("player {who} {k}"));
            }
        }
        for key in ["hall-bench-0","hall-bench-1"] {
            let bench=im.nodes[&in_building("int-music-room",key)];
            let sat=soul.act("eden:sit", Some(bench), BTreeMap::new());
            let seated=last_frames(&dir).values().any(|f| f.0 == bench);
            let rose=sat.clone().and_then(|_| soul.act("eden:rise", None, BTreeMap::new()));
            let back=return_to_door(&mut soul);
            let door = at_door();
            println!("BENCH {who} {key} sat {sat:?} seated {seated} rose {rose:?} back {back:?} door {door}");
            if sat.is_err() || !seated || rose.is_err() || back.is_err() || !door {
                wrong.push(format!("bench {who} {key}"));
            }
        }
'''+s[b:]
p.write_text(s)
