#!/usr/bin/env bash
# The gateway's and the directory's units on real systemd, each with a cause that passes after 15 s. Root, a disposable
# machine only. services-again.sh <units before> <units after> <programs>
set -uo pipefail
[ "$(id -u)" = 0 ] && [ ! -e /etc/souls ] && [ ! -e /usr/local/lib/souls ] || { echo "a disposable machine, as root" >&2; exit 2; }
before=$1 after=$2 bin=$3 U=/etc/systemd/system G=souls-gateway@w D=souls-directory bad=0
no() { echo "NO  $*"; bad=1; }
yes() { echo "yes $*"; }
systemctl --version | head -1
useradd --system --user-group souls
mkdir -p /etc/souls /usr/local/lib/souls/templates /var/lib/souls/{w,worlds/directory,directory/placement-backup}
install -m 755 "$bin/gatewayd" "$bin/directoryd" /usr/local/lib/souls/
cp /usr/bin/true /usr/local/lib/souls/true
for k in view mailbox host; do openssl rand -hex 32 > /etc/souls/$k.key; done
echo '{"format":"souls/world-authority/1","worldsRoot":"/var/lib/souls/worlds","worlds":{}}' > /etc/souls/authority.json
mkdir -p /etc/souls/placement-data && cp /etc/souls/authority.json /etc/souls/placement-data/
echo "DIRECTORYD_ARGS=--listen 127.0.0.1:7310 --public-url http://127.0.0.1:7310 --test-sign-in --store /var/lib/souls/directory/accounts.sqlite --view-key /etc/souls/view.key --mailbox-key /etc/souls/mailbox.key" > /etc/souls/directory.args
echo "GATEWAYD_ARGS=--listen 127.0.0.1:7501 --world /var/lib/souls/w/world.sock --tokens /var/lib/souls/w/tokens --build $(printf '00%.0s' $(seq 34))" > /etc/souls/gateway-w.env
chown -R root:souls /etc/souls && chmod -R g+rX /etc/souls
chown -R souls:souls /var/lib/souls
port() { [ "$1" = $G ] && echo 7501 || echo 7310; }
up() { [ "$(systemctl is-active $1)" = active ] && (exec 3<> "/dev/tcp/127.0.0.1/$(port $1)") 2> /dev/null; }
state() { systemctl show "$1" -p ActiveState,SubState,NRestarts --value | paste -sd ' '; }
lay() {
  systemctl stop $G $D 2> /dev/null
  cp "$1/souls-gateway@.service" "$1/souls-directory.service" $U/
  systemctl daemon-reload; systemctl reset-failed $G $D 2> /dev/null
}
tokens() { install -o souls -g souls -m 600 /dev/null /var/lib/souls/w/tokens; }
store() { chown "$1" /var/lib/souls/directory; chmod "$2" /var/lib/souls/directory; }
wait_up() { local t0=$SECONDS; until up "$1"; do [ $((SECONDS - t0)) -lt "$2" ] || return 1; sleep 0.2; done; echo "    $1 answers after $((SECONDS - t0)) s"; }

echo "== without any cause (the later units)"
lay "$after"; tokens
systemctl start $G $D
for s in $G $D; do wait_up $s 10 && yes "$s runs here" || { no "$s does not run here"; journalctl -u $s -n 15 --no-pager -o cat; }; done
[ $bad = 0 ] || exit 1

for arm in before after; do
  echo "== $arm: 15 s without the tokens file, 15 s with the store's folder unwritable"
  lay "${!arm}"
  rm -f /var/lib/souls/w/tokens
  find /var/lib/souls/directory -mindepth 1 -maxdepth 1 ! -name placement-backup -exec rm -rf {} +
  store root:root 555
  systemctl start $G $D
  for i in $(seq 15); do
    sleep 1
    case $i in 3|8|14)
      echo "  $i s: gateway $(state $G); directory $(state $D)"
      SRC=$OPS node --input-type=module -e 'const { services, GATEWAY } = await import(process.env.SRC + "/watch/look.mjs"); for (const s of services([GATEWAY("w")]) ?? []) console.log("    the look says:", JSON.stringify(s))' ;;
    esac
  done
  tokens; store souls:souls 750
  echo "  the causes are gone"
  for s in $G $D; do
    if wait_up $s 35; then got=up; else got=down; fi
    echo "  $s: $got, $(state $s)"
    case $arm-$got in before-down) yes "before: $s stays down" ;; after-up) yes "after: $s came up by itself" ;; *) no "$arm: $s is $got" ;; esac
  done
  journalctl -u $D -n 3 --no-pager -o cat | cut -c1-160
done

echo "== does a good run make the wait short again?"
gap() {
  local n t0
  n=$(systemctl show $G -p NRestarts --value)
  t0=$(date +%s%N)
  systemctl kill -s KILL $G; sleep 0.3
  until up $G; do sleep 0.1; [ $((($(date +%s%N) - t0) / 1000000000)) -lt 60 ] || break; done
  echo "  after $n restarts and $1 s of a good run: back in $((($(date +%s%N) - t0) / 1000000)) ms"
}
for _ in $(seq 9); do sleep 6; gap 6; done
sleep 45; gap 45
systemctl restart $G; wait_up $G 10; echo "  after systemctl restart: $(state $G)"; sleep 5; gap 5

echo "== the seven units as systemd reads them"
for f in "$after"/souls-{agents,directory,gateway@,host,mcp,origin,watch-look}.service; do
  systemd-analyze verify "$f" 2>&1 | grep -iE "unknown|ignoring|RestartSteps|StartLimit" && no "${f##*/}"
done
for u in souls-agents souls-host souls-mcp souls-origin souls-watch-look $D $G; do
  [ -f "$U/${u/@w/@}.service" ] || cp "$after/$u.service" $U/
done
systemctl daemon-reload
for u in souls-agents souls-host souls-mcp souls-origin souls-watch-look $D $G; do
  got=$(systemctl show $u -p StartLimitIntervalUSec,RestartSteps,RestartMaxDelayUSec,Restart | sort | paste -sd ' ')
  case $got in *"RestartMaxDelayUSec=5s RestartSteps=10 StartLimitIntervalUSec=0"*) yes "$u: $got" ;; *) no "$u: $got" ;; esac
done
systemctl stop $G $D
[ $bad = 0 ] && echo "services-again: well" || { echo "services-again: NOT well"; exit 1; }
