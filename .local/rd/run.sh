# run.sh <oo|on|no|nn|shown>: first letter the words (o: main's content, n: the head's), second the client's src (o: main's, n: the head's); the tools are the head's in all.
set -o pipefail; O=$RUNNER_TEMP/rd; mkdir -p $O/log $O/out; export BRAIN_MODE=fake V2_BIN=$O/new/bin V2_REPLICA_PKG=$O/new/pkg; c=$1; T() { echo "== $1 $(date +%T)"; }
case $c in shown) W=n; S=n;; shown-before) W=n; S=o; c=shown;; *) W=${c:0:1}; S=${c:1:1};; esac
[ $W = o ] && export SOULS_CHECKOUT=$O/words-old || export SOULS_CHECKOUT=$O/words-new; C=$O/client; [ $S = o ] && { rm -rf $C/src; cp -r $O/client-old/src $C/src; }
ln -sfn $ROOT/node_modules $O/words-old/node_modules; ln -sfn $ROOT/node_modules $O/words-new/node_modules; for d in $(cd $ROOT && git ls-files '*/package.json' | xargs -n1 dirname); do [ -d $ROOT/$d/node_modules ] && for t in old new; do [ -e $O/words-$t/$d/node_modules ] || ln -s $ROOT/$d/node_modules $O/words-$t/$d/node_modules 2>/dev/null; done; done
cd $C; (npm ci --ignore-scripts 2>&1 | tail -2; node tools/kit.mjs fetch | cut -c1-200) || exit 1; cp $ROOT/.local/rd/{rd.mjs,shown.mjs,mine.json} tools/client-eval/names/
[ $c = shown ] && { T shown; node tools/client-eval/names/shown.mjs 2>&1 | tee $O/log/shown.log; exit $?; }
r=0; for w in bombay eden mars; do T "$c $w"; node --max-old-space-size=5000 tools/client-eval/names/rd.mjs $w $O/out/$w.$c.json 2>&1 | cut -c1-900 || r=1; done; T end; exit $r
