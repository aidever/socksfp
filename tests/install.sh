#!/usr/bin/env bash
# Exercise install/upgrade/rollback in staging, without service-manager changes.
set -euo pipefail
cd "$(dirname "$0")/.."
export DESTDIR
DESTDIR=$(mktemp -d)
trap 'rm -rf "$DESTDIR"' EXIT
export SOCKSFP_BIN=${SOCKSFP_BIN:-target/debug/socksfp}
./install.sh
bin="$DESTDIR/usr/local/bin/socksfp"
conf="$DESTDIR/etc/socksfp/config.toml"
cmp "$bin" "$SOCKSFP_BIN"
echo "# test configuration marker" >>"$conf"
./install.sh
grep -q 'configuration marker' "$conf"
cmp "$bin" "$bin.previous"
./install.sh rollback
cmp "$bin" "$SOCKSFP_BIN"
./install.sh uninstall
test ! -e "$bin"
test -s "$conf"
