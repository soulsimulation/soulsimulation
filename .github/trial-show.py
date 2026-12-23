# For the trial only: main's test as it is, with how the first archiver stands when the second opens.
import sys
p="crates/worldd/src/serve.rs"; s=open(p).read()
def sub(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a[:80]); s=s.replace(a,b)
mode=sys.argv[1]
if "rest" in mode:
    # The first one comes to rest before the claim is taken from it.
    sub("            taken.store(true, SeqCst);\n            let private","            std::thread::sleep(std::time::Duration::from_millis(400));\n            taken.store(true, SeqCst);\n            let private")
if "say" in mode:
    sub("            let (_, ended) = old.ends();\n            assert_eq!(ended.expect_err(\"it ends\").name, \"claim-taken\", \"{what}\");","            println!(\"SAY {what}: the first had ended by itself: {}\", old.thread.is_finished());\n            let (_, ended) = old.ends();\n            assert_eq!(ended.expect_err(\"it ends\").name, \"claim-taken\", \"{what}\");")
open(p,"w").write(s)
