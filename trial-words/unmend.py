import sys
p = sys.argv[1]
s = open(p).read()
i = s.index("        let first = match end {")
j = s.index("        };\n", i) + len("        };\n")
s = s[:i] + """        let from = end.map_or(since, |end| end + 1);
        let first = self.said.partition_point(|(s, _)| !ahead && *s < from);
        let _ = self.log_said;
""" + s[j:]
open(p, "w").write(s)
