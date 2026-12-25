#!/bin/bash
# As root on a throw-away machine with a real systemd: what `release.sh reads` says of made-up units, against what
# those units really do when they are started.
set -euo pipefail
R=$1 E=/etc/madeup D=/var/lib/madeup U=/etc/systemd/system
systemctl --version | head -1
useradd -r world 2> /dev/null || true
mkdir -p $E $D/worlds/worlds/{one,two}; chmod 755 $E
cat > /usr/local/bin/starts <<'P'
#!/bin/sh
# what a world's start does with these settings
[ -n "$SOULS_BACKUP_URL" ] || exec sleep 300
k=$(head -n 1 "$SOULS_BACKUP_KEY_FILE") || exit 9
[ "$(printf %s "$k" | wc -c)" -ge 16 ] || exit 9
exec sleep 300
P
chmod 755 /usr/local/bin/starts
unit() { printf '[Service]\nUser=world\nGroup=world\nEnvironmentFile=-%s/none.env\nEnvironmentFile=-%s/secrets.env\nNoNewPrivileges=yes\nProtectSystem=strict\nProtectHome=yes\nPrivateTmp=yes\nExecStart=/usr/local/bin/starts %s\n' $E $E "$1"; }
unit '%i' > "$U/worldd@.service"; unit '' > $U/souls-directory.service
dropin() {
  local d
  for d in "worldd@.service.d" souls-directory.service.d; do
    mkdir -p "$U/$d"
    printf '[Service]\nLoadCredential=a-key:%s\nExecStart=\nExecStart=/usr/bin/env "SOULS_BACKUP_KEY_FILE=${CREDENTIALS_DIRECTORY}/a-key" /usr/local/bin/starts %s\n' "$1" "$([ "$d" = souls-directory.service.d ] || echo %i)" > "$U/$d/25-made-up.conf"
  done
}
# raw <lines>: a drop-in of these lines for both units
raw() { local d; for d in "worldd@.service.d" souls-directory.service.d; do mkdir -p "$U/$d"; printf '[Service]\n%b\n' "$1" > "$U/$d/25-made-up.conf"; done; }
START='ExecStart=\nExecStart=/usr/bin/env "SOULS_BACKUP_KEY_FILE=${CREDENTIALS_DIRECTORY}/a-key" /usr/local/bin/starts x'
bad=0
ask() { # <what> <yes|no>
  local s=0 out truth=yes u
  systemctl daemon-reload
  systemctl stop worldd@one worldd@two souls-directory 2> /dev/null || true
  systemctl reset-failed 2> /dev/null || true
  # running before the settings changed, as on a real machine: they are asked while up
  mv $E/secrets.env $E/kept.env; mkdir -p /tmp/off
  for u in worldd@.service.d souls-directory.service.d; do [ ! -d "$U/$u" ] || mv "$U/$u" "/tmp/off/$u"; done
  systemctl daemon-reload; systemctl start worldd@one worldd@two souls-directory
  mv $E/kept.env $E/secrets.env
  for u in worldd@.service.d souls-directory.service.d; do [ ! -d "/tmp/off/$u" ] || mv "/tmp/off/$u" "$U/$u"; done
  systemctl daemon-reload
  out=$(RELEASE_ETC=$E RELEASE_DATA=$D RELEASE_LIB=$D/lib RELEASE_UNITS=$U bash "$R" reads 2>&1) || s=$?
  systemctl is-active worldd@one worldd@two souls-directory | sort | uniq -c
  for u in worldd@one worldd@two souls-directory; do systemctl restart $u 2> /dev/null || truth=no; done
  sleep 1
  for u in worldd@one worldd@two souls-directory; do systemctl is-active --quiet $u || truth=no; done
  echo "== $1: wanted $2, a real restart: $truth, the check: exit $s: $out"
  [ ! -e $E/reads-check.txt ] || sed 's/^/   note: /' $E/reads-check.txt
  systemctl show worldd@one -p LoadState
  if [ "$2" = warned ]; then [ $truth = yes ] && [ $s = 0 ] && [[ $out == *"warn: release.reads: 3 of 3 could not be asked"* ]] || { echo "   WRONG"; bad=1; }; return; fi
  [ "$truth" = "$2" ] && { [ "$2" = yes ] && [ $s = 0 ] && [[ $out == "reads: all 3 "* ]] || { [ "$2" = no ] && [ $s = 3 ]; }; } || { echo "   WRONG"; bad=1; }
  if grep -q 'madeup\|passphrase' <<< "$out"; then echo "   SAYS TOO MUCH"; bad=1; fi
}
key() { printf '%s\n' "$2" > "$1"; chown root:"$3" "$1"; chmod "$4" "$1"; }
echo 'SOMETHING=else' > $E/secrets.env; ask "no bucket" yes
printf 'SOULS_BACKUP_URL=s3:https://store.test/b\n' > $E/secrets.env; ask "a bucket and no key" no
printf 'SOULS_BACKUP_URL=s3:https://store.test/b\nSOULS_BACKUP_KEY_FILE=%s/plain.key\n' $E > $E/secrets.env; chmod 600 $E/secrets.env
key $E/plain.key 'a passphrase of the test' world 640; ask "the old way, readable by its group" yes
key $E/plain.key 'a passphrase of the test' root 640; ask "the old way, root's alone" no
dropin $E/plain.key; ask "a drop-in gives root's file as a credential" yes
key $E/plain.key 'short' root 640; ask "a drop-in, the key too short" no
rm $E/plain.key; ask "a drop-in, the file gone" no
key $E/plain.key 'a passphrase of the test' root 640
raw "LoadCredential = a-key:$E/plain.key\n$START"; ask "blanks round the sign" yes
raw "SetCredential=a-key:a passphrase in the unit\n$START"; ask "a credential whose text is in the unit" warned
raw "LoadCredential=a-key:%E/madeup/plain.key\n$START"; ask "a credential by another specifier" warned
raw "ExecStart=/usr/local/bin/starts x"; ask "a drop-in with a second start line" no
raw "EnvironmentFile=$E/gone.env"; printf 'SOMETHING=else\n' > $E/secrets.env; ask "a required settings file that is not there" no
touch $E/gone.env; ask "a required settings file that is there" yes
[ $bad = 0 ] && echo "ALL AS WANTED"
exit $bad
