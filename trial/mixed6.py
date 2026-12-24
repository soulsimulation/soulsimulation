# Trial only: the bay and the shade by two of 2.00 m with two of the usual height, or two of 1.70 m, in two orders of joining.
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
for other in ['usual', 'short']:
    for (order, crew) in [('turns', ['tall', other] * 2), ('pairs', [other] * 2 + ['tall'] * 2)]:
        for (place, what) in [('bay', 'BAY'), ('shade', 'ROOF')]:
            crew_ = ', '.join('"%s"' % c for c in crew)
            t += f'''#[test]
fn mixed_{other}_{order}_{place}() {{
    tall("mixed-{other}-{order}-{place}", {what}, [{crew_}]);
}}

'''
for (place, what) in [('bay', 'BAY'), ('shade', 'ROOF')]:
    t += f'''#[test]
fn four_short_{place}() {{
    tall("four-short-{place}", {what}, ["short"; 4]);
}}

'''
s = s.replace(a, t + a)
open(p, 'w').write(s)
