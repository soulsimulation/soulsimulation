# pace.sh: before and after on one machine, in turn: what a find costs.
set -o pipefail; O=$RUNNER_TEMP/rd; mkdir -p $O/out; for k in 1 2; do for c in oo on nn; do cp -r $O/client $O/c-$k-$c; done; done
for k in 1 2; do for c in oo on nn; do ( cd $O; mv client client-kept; mv c-$k-$c client; ARMS_WORLDS="eden bombay" bash $ROOT/.local/rd/run.sh $c 2>&1 | grep -aE "^SUM|ENDS|^== |Error" | cut -c1-420; rm -rf client; mv client-kept client ); done; done
