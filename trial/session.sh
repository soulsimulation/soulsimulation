# TRIAL, never merged (#10183): plays a test person's scripts, 1.sh, 2.sh, ..., one after another on one clean machine, as
# they were typed: programs a script leaves running stay up. Only the last one's output is of interest; all are printed.
T=$GITHUB_WORKSPACE/trial; export PATH=$(cd "$GITHUB_WORKSPACE" && bash .github/scripts/install-caddy.sh | tail -1):$PATH
# The machine's own Rust, which stays where it is when HOME moves.
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
export HOME=$RUNNER_TEMP/person; mkdir -p "$HOME"; cd
unset GITHUB_TOKEN GH_TOKEN GITHUB_WORKSPACE GITHUB_REPOSITORY GITHUB_SHA GITHUB_REF
for f in $(ls "$T/rounds" | sort -n); do
  echo "=== ROUND ${f%.sh}"; s=$(date +%s)
  timeout 2400 bash "$T/rounds/$f" > "$RUNNER_TEMP/$f.log" 2>&1 < /dev/null; code=$?
  head -c 30000 "$RUNNER_TEMP/$f.log"; echo; echo "=== END ${f%.sh}: exit $code, $(( $(date +%s) - s )) s"
done
exit 0
