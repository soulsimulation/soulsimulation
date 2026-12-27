# diag.py <gatewayd/src>: writes down ($WORDS_DIAG) each word made of what the world sent (number, speaker, kind, moment, text) and
# what the store did with each it was given. Trial only.
import sys
d=sys.argv[1]
def ed(f,*rs):
    s=open(d+'/'+f).read()
    for a,b in rs:
        assert s.count(a)==1,(f,a,s.count(a)); s=s.replace(a,b)
    open(d+'/'+f,'w').write(s)
ed('inbox.rs',('''    Item {
        id,
        kind,
        speaker,
        words,
        said_at: at / 1_000,
        invitation,
    }
}
''','''    let n = match kind {
        Kind::Whisper => "whisper",
        Kind::Named => "aloud",
        Kind::Invitation => "invitation",
    };
    let by = replica::world_model::show(speaker);
    diag(&format!("MADE {id}-{} number {sequence} speaker {by} kind {n} moment {at} text {words:?}", at / 1_000));
    Item {
        id,
        kind,
        speaker,
        words,
        said_at: at / 1_000,
        invitation,
    }
}
/// Trial only.
pub(crate) fn diag(line: &str) {
    if let Some(f) = std::env::var_os("WORDS_DIAG")
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f)
    {
        let _ = std::io::Write::write_all(&mut f, format!("{line}\\n").as_bytes());
    }
}
'''))
s=open(d+'/inbox_store.rs').read()
a='        let own = format!("{}-{}", item.id, item.said_at);\n        let mut back = false;\n'
mended=s.count(a)==0
if mended: a='        let own = format!("{}-{}", item.id, item.said_at);\n        let says = says(&item);\n'
assert s.count(a)==1
s=s.replace(a,'''        let own = format!("{}-{}", item.id, item.said_at);
        let named = format!("{own} text {:?}", item.words);
        crate::inbox::diag(&format!("GIVEN {named}"));
'''+a.split('\n',1)[1])
i=s.index(a.split('\n')[0]); j=s.index('                return Ok(());\n',i)
assert j-i<2500
s=s[:j]+'                crate::inbox::diag(&format!("DROPPED {named}"));\n'+s[j:]
open(d+'/inbox_store.rs','w').write(s)
