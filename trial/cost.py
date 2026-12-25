p='v2/crates/worldd/src/assembly.rs'; s=open(p).read()
a="unheld.set(over::clear_place(&*tree, &judged, ask, feed));"
assert s.count(a)==1
s=s.replace(a,'''let from_here = std::time::Instant::now();
                                    let place = over::clear_place(&*tree, &judged, ask, feed);
                                    eprintln!("COST clear {} us: {}", from_here.elapsed().as_micros(), place.is_some());
                                    unheld.set(place);''')
open(p,'w').write(s)
