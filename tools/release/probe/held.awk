{ gx=$4; gz=$5; x=$10; z=$11; gsub(/[^-0-9]/,"",x); gsub(/[^-0-9]/,"",z); d=sqrt((x-gx)^2+(z-gz)^2); w = d<=5 ? "at the goal" : (/headroom/ ? "stopped, headroom" : "stopped, other") }
{ n[w]++; if (d>5) print "ROW", NAME, $0 }
END { for (w in n) print "SUM", NAME, w, n[w] }
