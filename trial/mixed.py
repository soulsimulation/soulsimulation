# Trial only: the bay and the shade by two of 1.70 m and two of 2.00 m, in two orders of joining.
p = 'v2/crates/worldd/tests/edit_served/member_bay.rs'
s = open(p).read()
a = '''          {{"preset":"tall","hash":"{}","size":"standard","height":2000,"hover":0}},
'''
assert s.count(a) == 1
s = s.replace(a, a + '''          {{"preset":"short","hash":"''' + '67' * 32 + '''","size":"standard","height":1700,"hover":0}},
''')
a = 'type Whole = (&\'static str, &\'static str, (usize, usize));\n'
assert s.count(a) == 1
t = ''
for (name, tag, what, crew) in [
    ('mixed_turns_bay', 'mixed-turns-bay', 'BAY', '["tall", "short", "tall", "short"]'),
    ('mixed_pairs_bay', 'mixed-pairs-bay', 'BAY', '["short", "short", "tall", "tall"]'),
    ('mixed_turns_shade', 'mixed-turns-shade', 'ROOF', '["tall", "short", "tall", "short"]'),
    ('mixed_pairs_shade', 'mixed-pairs-shade', 'ROOF', '["short", "short", "tall", "tall"]'),
]:
    t += f'''#[test]
fn {name}() {{
    tall("{tag}", {what}, {crew});
}}

'''
s = s.replace(a, t + a)
open(p, 'w').write(s)
