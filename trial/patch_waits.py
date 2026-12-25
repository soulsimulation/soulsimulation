# TRIAL: prints each tick a crossing waits for landing_met alone, and each time the new part of `coming` answers yes.
import sys
h, r = sys.argv[1:]
s = open(h).read()
a = "&& !controller.landing_met(body, &t, LANDING_ROOM)\n                    && !controller.oncoming(body, &t)\n                    && !controller.abreast(body, &t, LANDING_ROOM) =>"
assert s.count(a) == 1
s = s.replace(a, '&& !controller.oncoming(body, &t)\n && !controller.abreast(body, &t, LANDING_ROOM)\n && !{ let m = controller.landing_met(body, &t, LANDING_ROOM); if m { eprintln!("RDMET {at} {}", replica::world_model::show(body)); } m } =>')
open(h, "w").write(s)
s = open(r).read()
a = "lands_here && (toward || held)"
assert s.count(a) == 1
s = s.replace(a, '{ let x = lands_here && (toward || held); if x { eprintln!("RDCOM {} {} {} {} {} {held}", host.now(), replica::world_model::show(host.body()), replica::world_model::show(n.id), left / 1000, gap / 1000); } x }')
open(r, "w").write(s)
