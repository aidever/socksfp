# socksfp · 按 SOCKS5 账号切换出口 TCP 指纹

**同一个出口 IP，同一个 SOCKS5 端口，四套 TCP SYN 指纹模板。**

Windows 电脑、iPhone 和安卓手机都连到一台普通的 Linux 代理时，目标网站收到的 TCP 握手通常都来自这台 Linux 主机。socksfp 让每台设备用自己的账号选择出口模板。地址和端口保持不变，客户端只需支持标准 SOCKS5 用户名和密码认证。

[下载 Linux 版](https://github.com/aidever/socksfp/releases/latest) · [对比四种指纹](https://aidever.github.io/socksfp/tcp-fingerprint/) · [安装](https://aidever.github.io/socksfp/install/) · [商家 API](https://aidever.github.io/socksfp/api/) · [English](README.en.md)

## 换个账号，SYN 包里什么会变？

同一份订阅自动生成以下四个账号。以 `demo` 为示例前缀，每个账号都有独立密码。表中数值是[模板目标](core/src/template.rs)。

| 设备 | SOCKS5 用户名示例 | 初始 TTL | 窗口缩放 WS | SYN 窗口 | TCP 选项顺序 |
| --- | --- | ---: | ---: | ---: | --- |
| Windows | `demo-windows` | 128 | 8 | 65535 | MSS NOP WS NOP NOP SACK |
| iOS / macOS | `demo-apple` | 64 | 6 | 65535 | MSS NOP WS NOP NOP TS SACK EOL |
| Android | `demo-android` | 64 | 9 | 65535 | MSS SACK TS NOP WS |
| Linux | `demo-linux` | 64 | 7 | 64240 | MSS SACK TS NOP WS |

**Linux 接收端实测** · 固定出口 IP 和目标，关闭模板时四个账号的 TTL / WS 都是 `64 / 7`。切到默认 `socket` 模式后，Windows 为 `128 / 7`，iOS / macOS 为 `64 / 6`，Android 和 Linux 均为 `64 / 7`。实际缩放受内核和接收缓冲上限影响，四个账号的选项顺序仍相同。

**要改变 SYN 窗口值和选项布局，需要在最终出口启用 TC eBPF。** 当前环境已验证编译，尚未验证内核实际改写。[查看实验条件和复测方法](docs/validation.md#tcp-syn-对照实验)

socksfp 只影响本机新建的出站 TCP 连接。它不修改浏览器、HTTP User-Agent 或 TLS ClientHello，也不模拟完整操作系统。UDP 没有 TCP SYN。

## 谁能用？

- **自建出口** · 一台 Linux 服务器就能为不同设备提供不同模板。使用 iPhone 和 Mac 时选择同一个 iOS / macOS 模板。
- **已有代理入口** · 如果上游软件支持按设备指定 SOCKS5 出站账号，可以保留现有客户端和入口协议，让 socksfp 在最后一跳连接目标。
- **代理服务商** · 在自己控制的出口主机上运行。从订单系统调用一次 API，交付一份订阅和四组凭据。支持独享或共享 IP，每份订阅单独计量。

只有第三方住宅代理的地址和密码时，无法用本机 socksfp 改变对方服务器发出的 TCP 握手。

## 订阅与出口管理

四个账号共用订阅的流量、带宽和并发上限。一个用户可以拥有多份订阅。共享出口上的不同订阅各有自己的凭据，能分别停用、续期和加量。

![socksfp 管理面板示例，按 Windows、iOS / macOS、Android、Linux 统计流量](docs/assets/console.png)

Rust 单文件服务，内嵌 Web 面板和 SQLite，提供 CLI、REST API 与 Webhook。支持 TCP CONNECT 与按订阅启用的 UDP ASSOCIATE，不支持 BIND 和 UDP 分片。

## 在本机试用

本次 Linux x86_64 发行包需要 glibc 2.34 或更新版本，已内嵌界面和 SQLite。从解压目录运行：

```sh
./socksfp demo
```

打开 [本机演示面板](http://127.0.0.1:9080)。演示只开放回环地址上的管理面板，使用临时示例数据，退出后清空。可用 `demo --port 9081` 避开端口冲突。不要代理或转发演示面板到公网。

使用源码时，先在本目录运行 `make demo`。需要 Linux、现代 Rust stable（含 2024 edition）、C 工具链、make、Node.js 22.12+ 和 npm。原项目目录和 Shadowsocks 均不参与构建。

## 启动空白节点

```sh
./socksfp check
./socksfp serve
# 另一个终端，在同一目录中
./socksfp token
```

1. 在 [本机管理面板](http://127.0.0.1:9080) 输入令牌。首次启动创建 `./data`，无预置用户或代理密码。
2. 添加出口。选择已配置的本机接口和地址。独享容量为 1，共享需设置容量。公网 IP 用于标识 NAT 映射，不会配置 NAT、网卡或路由。
3. 创建订阅。选择现有用户或同时创建新用户，选择可用出口，设置到期时间和额度。高级设置中可限制来源 CIDR、并发、上下行速率和 UDP。
4. 在订阅详情中查看凭据。复制单个或全部连接，客户端按设备选择一个账号。默认监听 `127.0.0.1:1080`；对外连接地址需要与用户实际可达的地址一致。
5. 查看流量统计、在线连接和系统设置。演示数据不会进入正式节点。

管理 API 仅允许绑定回环地址。远程管理可用 SSH 本地端口转发。SOCKS5 用户名和密码使用明文子协商，请限于受信内网或加密通道。不要把管理令牌、密钥、连接链接或备份发到公开渠道。协议见 [RFC 1928](https://www.rfc-editor.org/rfc/rfc1928) 和 [RFC 1929](https://www.rfc-editor.org/rfc/rfc1929)。

## 构建和部署

```sh
make                # 含 Web 的常规 Linux release
make ebpf           # 另需支持 BPF 的 clang 和 linux-libc-dev
sudo ./install.sh   # 使用本地 target/release/socksfp
```

使用已打包的二进制时，在解压目录执行 `sudo env SOCKSFP_BIN=./socksfp ./install.sh`。支持 systemd 的主机上，脚本创建专用用户，安装服务并检查经过认证的健康接口。不会修改防火墙、路由、内核参数或旧 ssfp 服务。已有配置会保留。先检查 9080、1080 端口是否空闲，升级会中断现有连接。

| 位置 | 用途 |
| --- | --- |
| /usr/local/bin/socksfp | 节点程序 |
| /etc/socksfp/config.toml | 监听、静态网络设置、Webhook |
| /var/lib/socksfp | 数据库及本地密钥 |
| /etc/systemd/system/socksfp.service | 服务单元 |

```sh
sudo socksfp --data /var/lib/socksfp token
sudo socksfp --config /etc/socksfp/config.toml --data /var/lib/socksfp ctl GET system/health
sudo journalctl -u socksfp -n 50
```

- 通过不同的 `--data`、`--config` 和端口运行独立实例。一个数据目录同时只允许一个服务进程。
- 编辑 [配置](deploy/config.toml) 后需重启服务。管理面板对用户、出口和订阅的变更即时生效。策略、出口及凭据变化会断开相关连接。
- 多个监听地址共用同一套账号。入口未实现按端口隔离账号。出口按本地 IP 与接口绑定，只支持与该源地址同族的目标，不会回退到另一 IP。地址消失时应重新核对绑定。当前未自动跟踪 PPPoE 动态地址或配置策略路由。
- 出口状态检查本地地址与接口是否存在、是否有容量和额度，不代表公网连通性或对端实际看到的 NAT 地址。经上游 NAT 时，独享只保证节点数据库内的独占分配，需单独核验公网映射。
- 禁止回环、私有、链路本地和部分特殊目标。域名解析后按实际目标 IP 检查。DNS 使用节点系统解析器，不跟随每个出口。UDP 关联使用临时端口，由 TCP 控制连接维护。
- 使用 `web=false` 关闭面板，保留管理 API。命令行使用本地管理员身份；订单系统请使用可吊销的独立令牌。
- 未构建前端时，可单独运行 `cargo test --workspace`。直接使用 `cargo build` 只嵌入当时已有的 web/dist，缺失时根页面会提示重新构建。修改前端后请先 `make web`。
- [商家接入、幂等与迁移](docs/merchant.md) · [OpenAPI](docs/openapi.json) · [验证说明](docs/validation.md)

### 模板模式

| profiles | 行为 |
| --- | --- |
| off | 使用内核默认 TCP 行为 |
| socket | 默认。按模板设置套接字选项，SYN 布局沿用内核 |
| ebpf | 使用来自 ssfp 的 TC egress 模块，加载失败即退出 |

完整模式只用于有管理权限的节点，先在隔离环境验证。使用带 ebpf 特性的二进制，将配置中的 profiles 设为 ebpf，为每个出口接口在 interfaces 表中指定 L3 偏移。可将 [权限片段](deploy/ebpf.conf) 安装为 socksfp.service 的 systemd drop-in。正常的 socket 模式不需要该片段。默认不会提升网络权限。

`check` 校验配置、输出本机地址及编译能力，不会实际加载 eBPF。运行时请查看“系统设置”的挂载和改写计数。接口、内核、接收缓冲上限及中间网关均可能影响实际结果。未测试的内核或 ARM64 平台请先复核。即使挂载成功，也需在受控接收端核对 TCP 头。独立构建使用与旧 ssfp 不同的标记前缀，同一网络命名空间内应避免重复挂载同一程序。

### 备份与回退

1. 运行 `sudo socksfp --data /var/lib/socksfp backup /安全目录/节点.db`，目标文件必须不存在。命令使用 SQLite 在线备份并执行完整性检查。需另行安全保管 vault.key、admin.token、webhook.key 与配置文件。数据库含 API 令牌摘要和加密后的 SOCKS5 密码。丢失 vault.key 将无法恢复原有密码。
2. 恢复前停服并备份当前整个数据目录到独立位置。将备份复制到新的空目录并命名为 socksfp.db，同时恢复对应密钥，属主为服务用户，目录权限 0700、密钥权限 0600。不要混用旧 WAL 文件。先在隔离节点核对，再切换服务数据目录。
3. `sudo ./install.sh rollback` 切换到上一个二进制，要求数据库和配置版本兼容，不自动降级数据。卸载用 `sudo ./install.sh uninstall`，会保留系统账号、配置及数据。手工添加的 systemd drop-in 也需自行管理。

## 常见问题

**一张网卡能分配多个出口 IP 吗？** 可以。先把地址配置到 Linux 接口上，再按本地 IP 创建出口。对外可见地址与本地地址的对应关系取决于实际网络和 NAT。

**共享出口的用户会共用密码吗？** 不会。每份订阅各有四个独立凭据。四个账号共用本订阅的额度，多个订阅还受出口总上限约束。

## 许可与来源

从 v0.1.1 起，socksfp 自有部分采用 [MIT + NO CLAUDE（MITNC-1.0）](LICENSE)。这是一份源码可用许可。第 2 条排除 Anthropic 及所定义的关联方，也说明了独立用户选择开发工具的权利。详见 [许可原文](LICENSE) 和 [来源声明](NOTICE)。

v0.1.0 已按 MIT 发布。来自 [ssfp](https://github.com/aidever/ssfp/tree/0f0a99f) 的部分保留[上游 MIT 声明](core/LICENSE)，BPF 文件保留 MIT 或 GPL-2.0 双许可。第三方依赖沿用各自条款。
