#!/bin/sh
set -eu
cd "$(dirname "$0")"
bin=/usr/local/bin/conchy-battery
service=/var/service/conchy-battery
rule=/etc/udev/rules.d/92-conchy-xiaomi.rules
boot=/etc/runit/core-services/96-conchy-battery.sh
resume=/etc/elogind/system-sleep/95-conchy-battery
zzz=/etc/zzz.d/resume/95-conchy-battery
test "$(readlink "$service")" = /etc/sv/conchy-battery
for f in "$boot" "$rule" "$resume" "$zzz" "$bin.before-events"; do
    test ! -e "$f" && test ! -L "$f" || exit 1
done
target/release/conchy-battery restore
cp -p "$bin" "$bin.before-events"
install -o root -g root -m755 target/release/conchy-battery "$bin.next"
install -o root -g root -m644 hooks/96-conchy-battery.sh "$boot"
install -o root -g root -m644 hooks/92-conchy-xiaomi.rules "$rule"
install -o root -g root -m755 hooks/95-conchy-battery "$resume"
install -o root -g root -m755 hooks/95-conchy-battery "$zzz"
rollback() {
    cp -p "$bin.before-events" "$bin.rollback"
    mv -T "$bin.rollback" "$bin"
    for f in "$boot" "$rule" "$resume" "$zzz"; do unlink "$f"; done
    udevadm control --reload-rules
    sv up "$service"
}
trap rollback EXIT
sv down "$service"
mv -T "$bin.next" "$bin"
udevadm control --reload-rules
"$resume" post suspend
"$zzz"
before=$(stat -c %y /run/conchy-battery/confirmed)
udevadm trigger --action=change --subsystem-match=power_supply --sysname-match=ADP1
udevadm settle --timeout=10
after=$(stat -c %y /run/conchy-battery/confirmed)
test "$before" != "$after"
cmp /run/conchy-battery/confirmed /var/lib/conchy-battery/limit
echo "ADP1: $before -> $after"
unlink "$service"
trap - EXIT
cat /run/conchy-battery/confirmed
