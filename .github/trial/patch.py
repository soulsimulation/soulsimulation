p='crates/worldd/tests/edit_served/own_tower.rs';s=open(p).read()
a='''tower::own(&tower::library(), "mine:tower", false).to_json();'''
assert s.count(a)==1
s=s.replace(a,'''std::env::var("OWN_TOWER").map_or_else(|_| tower::own(&tower::library(), "mine:tower", false).to_json(), |p| std::fs::read_to_string(p).unwrap());''')
open(p,'w').write(s)
