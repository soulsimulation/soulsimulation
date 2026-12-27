"""python3 -I edit.py <served.rs> new|late|show: the new test of #11436, or the old one with a late subscription and its answers counted."""
import sys
p,what=sys.argv[1:]; s=open(p).read()
def one(a,b):
    global s
    assert s.count(a)>=1,a; s=s.replace(a,b,1)
if what in('late','show'):
    if what=='late':
        one("        std::thread::spawn(move || serve(&feed, 1, ours));\n        // Subscribes to the toggled","        std::thread::spawn(move || {\n            std::thread::sleep(Duration::from_millis(300));\n            serve(&feed, 1, ours)\n        });\n        // Subscribes to the toggled")
    one("            answer\n                .recv_timeout(Duration::from_secs(5))\n                .expect(\"an answer\");\n            for m in got.try_iter() {","            let a = answer.recv_timeout(Duration::from_secs(5)).expect(\"an answer\");\n            let Value::Map(a) = decode(&a).unwrap().value else { panic!() };\n            let Some(Value::Map(a)) = a.get(&2) else { panic!() };\n            eprintln!(\"ANSWER {seq} kind {:?} {:?}\", a.get(&3), a.get(&4).filter(|_| a.get(&3) == Some(&Value::Uint(2))));\n            for m in got.try_iter() {")
else:
    i=s.index("    #[test]\n    fn a1_committed_parts_feed_the_hub_on_the_view_tier() {"); j=s.index("    /// A say or a whisper by `body`, its words T8's")
    s=s[:i]+open(sys.argv[0].replace('edit.py','new.rs')).read()+"\n"+s[j:]
open(p,'w').write(s)
