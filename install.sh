#!/usr/bin/env bash
# Install only a locally built, trusted binary. Never changes firewall,
# routing, network addresses, sysctls or ssfp's service.
set -euo pipefail
cd "$(dirname "$0")"
prefix=${DESTDIR:-}
bin="$prefix/usr/local/bin/socksfp"
conf="$prefix/etc/socksfp/config.toml"
unit="$prefix/etc/systemd/system/socksfp.service"
src=${SOCKSFP_BIN:-target/release/socksfp}
action=${1:-install}
case "$action" in install|rollback|uninstall) ;; *) echo "usage: $0 [install|rollback|uninstall]" >&2; exit 2;; esac
if [[ -z $prefix ]]; then
  [[ $(id -u) == 0 && -d /run/systemd/system ]] || { echo "需要 root 和 systemd" >&2; exit 1; }
fi
if [[ $action == uninstall ]]; then
  if [[ -z $prefix ]]; then systemctl disable --now socksfp.service; fi
  rm -f "$unit" "$bin" "$bin.previous"
  if [[ -z $prefix ]]; then systemctl daemon-reload; fi
  echo "已卸载程序，数据、密钥和配置均保留"
  exit
fi
if [[ $action == rollback ]]; then src="$bin.previous"; fi
[[ -x $src ]] || { echo "缺少 $src，请先 make 或 make ebpf" >&2; exit 1; }
if [[ -z $prefix ]] && ! getent passwd socksfp >/dev/null; then
  useradd --system --user-group --home-dir /var/lib/socksfp --shell /usr/sbin/nologin socksfp
fi
install -d "$(dirname "$bin")" "$(dirname "$conf")" "$(dirname "$unit")"
if [[ ! -e $conf ]]; then install -m 0640 deploy/config.toml "$conf"; fi
if [[ -z $prefix ]]; then chgrp socksfp "$conf"; fi
"$src" --config "$conf" check >/dev/null
install -m 0755 "$src" "$bin.new"
if [[ -e $bin ]]; then cp -p "$bin" "$bin.previous"; fi
mv "$bin.new" "$bin"
install -m 0644 deploy/socksfp.service "$unit"
if [[ -n $prefix ]]; then exit; fi
systemctl daemon-reload
systemctl enable socksfp.service
systemctl restart socksfp.service
for attempt in {1..40}; do
  if "$bin" --config "$conf" --data /var/lib/socksfp ctl GET system/health >/dev/null 2>&1; then
    echo 'socksfp 已就绪。查看本机令牌：sudo socksfp --data /var/lib/socksfp token'
    exit 0
  fi
  sleep 0.25
done
echo '节点未就绪，检查 journalctl -u socksfp。若为升级可运行 install.sh rollback 恢复上一版二进制。' >&2
exit 1
