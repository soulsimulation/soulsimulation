import sys
p = sys.argv[1]
s = open(p).read()
a = """        let _ = world.events.send(answers::Event::RunTo { tick: 0, done });
        let _ = ran.recv();
"""
assert s.count(a) == 1
s = s.replace(a, """        let _ = world.events.send(answers::Event::RunTo { tick: 0, done });
        let at = ran.recv().map_or(0, |r| r.tick);
        println!("TRIAL: stands at tick {at}, one tick is run");
        let (done, ran) = std::sync::mpsc::channel();
        let _ = world.events.send(answers::Event::RunTo { tick: at + 1, done });
        let _ = ran.recv();
""")
open(p, "w").write(s)
