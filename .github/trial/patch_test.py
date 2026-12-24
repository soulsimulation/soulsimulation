# TRIAL: the served test with a pause between two edits, its refusals counted and the edit asked again.
import sys
p=sys.argv[1]; s=open(p).read()
i=s.index('fn i10418_everybody_has_their_turn'); j=s.index('\n}\n',i)
f=s[i:j]
def r(a,b):
    global f
    assert f.count(a)==1,(f.count(a),a); f=f.replace(a,b)
r('        let (mut version, mut edits) = (0, 0);\n','''        let (mut version, mut edits) = (0, 0);
        let pause: u64 = std::env::var("TRIAL_PAUSE_MS").unwrap().parse().unwrap();
        let (mut sequence, mut refused, mut took) = (0, 0, Vec::new());
''')
a=f.index('            for asked in ['); b=f.index('            edits += 2;\n')
f=f[:a]+'''            for undo in [false, true] {
                let asked_at = Instant::now();
                loop {
                    sequence += 1;
                    let asked = match undo {
                        false => edit_batch_intent(w, author, sequence, version, chairs.clone()),
                        true => asked_intent(w, author, sequence, version, &Asked::Undo),
                    };
                    let length = u32::try_from(asked.len()).unwrap().to_be_bytes();
                    link.write_all(&length).unwrap();
                    link.write_all(&asked).unwrap();
                    let got = socket_end(&mut link);
                    version = version.max(got.version);
                    if got.kind == 1 {
                        break;
                    }
                    refused += 1;
                    println!("TRIAL edit refused: {} {}", got.reason, got.detail);
                    assert!(asked_at.elapsed() < Duration::from_secs(60), "an edit for a minute");
                }
                took.push(asked_at.elapsed());
                std::thread::sleep(Duration::from_millis(pause));
            }
'''+f[b:]
r('        let mut longest = std::collections::BTreeMap::new();\n','''        took.sort();
        println!(
            "TRIAL edits done {edits}, refused {refused}, {:?} (median) {:?} (longest); {}",
            took[took.len() / 2],
            took.last(),
            ticks(w)
        );
        let mut longest = std::collections::BTreeMap::new();
''')
open(p,'w').write(s[:i]+f+s[j:])
