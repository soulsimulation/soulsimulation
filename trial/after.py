import sys
m=sys.argv[1]
def sub(p,a,b):
    s=open(p).read(); assert s.count(a)==1,(a,s.count(a)); open(p,'w').write(s.replace(a,b))
if m=='old-orders': sub('v2/crates/worldd/src/steps.rs','if self.hand_up_plans.found_none() && self.hand_up_plans.asks_others(plan, now)\n','if now < 0 && self.hand_up_plans.found_none()\n')
if m=='old-width': sub('v2/crates/worldd/src/engine/route.rs','radii: each().map(|b| class_radius(c, b) * 1000).collect(),','radii: { let most = each().map(|b| class_radius(c, b) * 1000).max()?; each().map(|_| most).collect() },')
