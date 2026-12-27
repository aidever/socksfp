"""Generate the public, JS-free GitHub Pages documentation with Python 3.11+."""
import json
import tomllib
from html import escape
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
BASE = "https://aidever.github.io/socksfp/"
REPO = "https://github.com/aidever/socksfp"
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text())["package"]["version"]
LATEST = REPO + "/releases/latest"
LICENSE = REPO + "/blob/main/LICENSE"
IMAGE = BASE + "assets/console.png"
PAGES = {
    "": (
        ("socksfp – 按 SOCKS5 账号切换出口 TCP 指纹，支持四种系统模板",
         "用一个出口 IP、一个 SOCKS5 端口，按账号为新连接选择 Windows、iOS / macOS、Android、Linux 四种 TCP SYN 模板。查看 TCP 指纹模拟的接收端实测与 eBPF 的适用范围。"),
        ("socksfp – Per-account TCP fingerprint profiles for SOCKS5",
         "One egress IP, one SOCKS5 port, four TCP SYN profiles. Switch Windows, iOS / macOS, Android and Linux profiles by account. Compare receiver measurements."),
    ),
    "tcp-fingerprint/": (
        ("SOCKS5 出口 TCP 指纹实测 – 四个账号的 TTL、窗口缩放和 SYN 选项 | socksfp",
         "同一个出口 IP 换 SOCKS5 账号，接收端能看到什么？对照关闭模板和默认 socket 模式的抓包结果，区分 TCP 指纹、TLS 指纹与 eBPF 改写范围。"),
        ("SOCKS5 TCP fingerprint comparison – TTL, window scale and SYN options",
         "Compare four SOCKS5 accounts on a single Linux egress. See measured TTL and window scale, TCP SYN profile targets, and the limits of socket mode and eBPF."),
    ),
    "install/": (
        ("在 Linux 安装 socksfp – 为 SOCKS5 账号选择 TCP 指纹模板",
         "下载和校验 socksfp，在 Linux 创建出口与四个 SOCKS5 账号，选择设备对应的 TCP SYN 模板，核对 socket 或 eBPF 模式。"),
        ("Install socksfp on Linux and choose a SOCKS5 TCP profile",
         "Verify the release, create an egress, choose a TCP SYN profile by SOCKS5 account and check whether the node is running socket or eBPF mode."),
    ),
    "api/": (
        ("socksfp 商家 API – 一次开通四个带 TCP 指纹模板的 SOCKS5 账号",
         "通过 REST API 为一个出口创建 Windows、iOS / macOS、Android 和 Linux 四个 SOCKS5 账号。按订阅管理配额、续期、迁移和 Webhook。"),
        ("socksfp API – Provision four SOCKS5 TCP profiles per subscription",
         "Provision four SOCKS5 accounts on one egress in a single request. Map device profiles, share quotas and manage renewals, imports and webhooks."),
    ),
}
LANGS = ("zh-CN", "en")
PREFIX = ("", "en/")


def link(page, lang):
    return BASE + PREFIX[lang] + page


def install(lang):
    def tr(zh, en):
        return (zh, en)[lang]

    tar = f"socksfp-{VERSION}-linux-x86_64.tar.gz"
    sums = f"socksfp-{VERSION}-SHA256SUMS"
    return f"""<article>
<p class="eyebrow">socksfp v{VERSION} / Linux x86_64</p>
<h1>{tr("安装与首次配置", "Install your first node")}</h1>
<p>{tr("预编译版需要 glibc 2.34 或更新版本。请先确认本机 1080 与 9080 端口空闲。", "The prebuilt Linux x86_64 binary requires glibc 2.34 or later. Check that ports 1080 and 9080 are free.")}</p>
<h2>{tr("下载安装包并校验", "Download and verify the archive")}</h2>
<p><a href="{REPO}/releases/tag/v{VERSION}">{tr("在 GitHub 查看发行包和校验清单", "View the files and checksums on GitHub")}</a></p>
<pre><code>set -e
base={REPO}/releases/download/v{VERSION}
curl -fLO "$base/{tar}"
curl -fLO "$base/{sums}"
grep '  {tar}$' {sums} | sha256sum -c -
tar -xzf {tar}
cd socksfp-{VERSION}</code></pre>
<h2>{tr("只试用面板", "Preview the console")}</h2>
<p>{tr("运行 <code>./socksfp demo</code>，在本机打开 <code>http://127.0.0.1:9080</code>。演示数据保存在内存中，不会开放 SOCKS5 服务。试用结束按 Ctrl+C 退出。", "Run <code>./socksfp demo</code> and open <code>http://127.0.0.1:9080</code> locally. The demo uses in-memory sample data and opens no SOCKS5 listener. Stop it with Ctrl+C before installing.")}</p>
<h2>{tr("安装 systemd 服务", "Install the systemd service")}</h2>
<pre><code>sudo env SOCKSFP_BIN=./socksfp ./install.sh
sudo socksfp --data /var/lib/socksfp token</code></pre>
<p>{tr("令牌用于登录管理面板，请勿公开。管理面板默认监听 127.0.0.1:9080，代理监听 127.0.0.1:1080。远程管理请使用 SSH 本地转发。标准 SOCKS5 密码认证采用明文传输，务必使用可信网络或加密通道。","Keep the login token private. Management listens on 127.0.0.1:9080, and SOCKS5 on 127.0.0.1:1080 by default. Use SSH forwarding for remote administration. SOCKS5 username and password authentication sends credentials in cleartext. Use a trusted network or an encrypted channel.")}</p>
<h2>{tr("如何分配多个出口 IP？", "How do I assign more than one IP?")}</h2>
<ol><li>{tr("在 Linux 上检查现有本地地址。安装程序不会修改防火墙、路由或网卡。","Check local addresses in Linux. The installer leaves the firewall, routes and interfaces unchanged.")}</li>
<li>{tr("在“出口管理”中为每个本地地址建立独立出口，分别设置独享或共享容量。上游 NAT 的公网地址仅用于标识。","In 出口管理 (Egress), create one egress per local address. Set capacity to one for exclusive allocation, or raise it to share the address. A public IP field only identifies a NAT mapping.")}</li>
<li>{tr("在“订阅管理”中为用户选择出口，设置额度和有效期。用订阅详情查看四个独立账号。","In 订阅管理 (Subscriptions), select a user and egress, set quota and expiry, then open the subscription to view its four credentials.")}</li></ol>
<h2>{tr("哪一个账号对应我的设备？","Which account matches my device?")}</h2>
<p>{tr("选择 Windows、iOS / macOS、Android 或 Linux 账号，把该账号的用户名和密码填入 SOCKS5 客户端。iPhone 与 Mac 都使用 iOS / macOS 账号，默认用户名后缀为 <code>-apple</code>。换账号后需新建连接。","Choose Windows, iOS / macOS, Android or Linux credentials in your SOCKS5 client. iPhone and Mac share the iOS / macOS account, identified by the default <code>-apple</code> suffix. A change applies to new connections.")} <a href="{link('tcp-fingerprint/',lang)}">{tr("比较四种模板","Compare profiles")} →</a></p>
<h2>{tr("检查实际运行模式", "Check the active profile mode")}</h2>
<pre><code>sudo socksfp --config /etc/socksfp/config.toml --data /var/lib/socksfp ctl GET system/health</code></pre>
<p>{tr("默认 socket 模式设置 TTL 或跳数上限以及 TCP 窗口限制，SYN 选项布局沿用内核。eBPF 模式要求内核权限和显式配置的接口。当前测试环境未能验证内核改写。","Socket mode applies TTL or hop-limit settings and TCP window constraints. SYN option layout stays with the kernel. The eBPF mode needs explicit interfaces and kernel permissions. Live kernel rewriting remains unverified in our test environment.")}</p>
<p><a href="{REPO}/blob/main/deploy/config.toml">{tr("配置示例","Example configuration")}</a> · <a href="{REPO}/blob/main/docs/validation.md">{tr("测试记录与范围","Validation notes (Chinese)")}</a></p>
</article>"""


def api(lang):
    def tr(zh, en):
        return (zh, en)[lang]

    sample = {"external_id":"O-1001", "user":{"name":"Alex","external_id":"C-1"},
              "egress_id":1, "quota_bytes":100000000000, "cycle":"monthly",
              "max_connections":200, "allow_udp":False}
    return f"""<article>
<p class="eyebrow">socksfp / REST API</p>
<h1>{tr("商家接入与订阅管理","SOCKS5 subscription API")}</h1>
<p>{tr("订单系统负责收款和续费决策。每个节点独立分配出口、执行配额并记录用量。同一订单的所有重试应发送到同一节点。","Your billing system owns payments and renewal decisions. Each node allocates egress capacity, enforces quotas and records usage. Send retries for the same order to the same node.")}</p>
<p><a href="{BASE}openapi.json">{tr("查看 OpenAPI 3.1 接口定义","Open the OpenAPI 3.1 contract")}</a></p>
<h2>{tr("四个账号对应哪些模板？","Which profile does each account select?")}</h2>
<p>{tr("同一份订阅的四个 SOCKS5 账号使用同一个出口 IP，但各自有独立的 TCP SYN 模板。接口的 profile 字段按以下方式显示。","Each subscription returns four SOCKS5 credentials sharing one IP. The profile field selects one of the following TCP SYN templates.")}</p>
<ul>{''.join(f"<li><code>{key}</code> → {name}</li>" for key,name,*_ in PROFILES)}</ul>
<p>{tr("iPhone 和 Mac 共用 iOS / macOS 模板，请保留原有的 apple 接口值和用户名。","iPhone and Mac share one profile. Keep the original apple API value and username.")} <a href="{link('tcp-fingerprint/',lang)}">{tr("对照模板和实测","Compare profiles with observations")} →</a></p>
<h2>{tr("从订单开通一份订阅","Provision a subscription")}</h2>
<p>{tr("在管理面板为接入系统单独创建业务操作密钥。以下请求发往自己的节点，示例中出口 1 已有空位。请勿将令牌或响应中的账号密码放入前端代码、聊天或日志。","Create a dedicated operator key in the console. Send this request to your own node, assuming egress 1 has capacity. Keep tokens and the response credentials out of client-side code, chats and logs.")}</p>
<pre><code>POST /api/v1/subscriptions
Authorization: Bearer &lt;operator-token&gt;
Idempotency-Key: open-O-1001
Content-Type: application/json

{escape(json.dumps(sample,indent=2),quote=False)}</code></pre>
<p>{tr("这份订阅每月有 100 GB，上传与下载合并计量。响应的 id 是订阅编号，accounts 是四组凭据。客户端应使用实际入口地址，出口 IP 只用于出站连接。","This grants 100 GB per month across upload and download. The response contains the subscription id and four entries in accounts. Clients connect to the listener address, which may differ from the egress IP.")}</p>
<h2>{tr("怎样防止重复开通或加量？","How do I prevent duplicate operations?")}</h2>
<p>{tr("每个动作使用唯一业务流水作为 Idempotency-Key，重试时保持键、路径和请求体一致。同一键配不同内容会返回 409。续期和加量必须带键。超时后可通过外部订单号核对。","Use a unique Idempotency-Key for each business operation. Keep the key, path and body unchanged on retry. Reusing a key with different data returns 409. Renewal and top-up requests require the header. Look up the external order ID after a timeout.")}</p>
<pre><code>GET /api/v1/subscriptions?external_id=O-1001
GET /api/v1/subscriptions/1/usage
GET /api/v1/events?after=10</code></pre>
<h2>{tr("怎样迁入已有账号？","How can I migrate existing accounts?")}</h2>
<p>{tr("管理员先用 POST /api/v1/import/preview 预检，逐项核对出口，再用 POST /api/v1/import 提交。每批最多 200 份，任意一行失败会回滚整批。预检不会预留容量。","As administrator, use POST /api/v1/import/preview to review egress assignments, then POST /api/v1/import to commit. A batch accepts up to 200 orders. One failed row rolls back the batch. Preview does not reserve capacity.")}</p>
<h2>{tr("Webhook 与对账","Webhook delivery and reconciliation")}</h2>
<p>{tr("接收端先校验时间戳与 HMAC-SHA256 签名，再按节点和事件 ID 去重。投递失败会重试，事件也可以按 ID 补查。当前版本尚未建立计费误差上限，正式结算前请进行故障和对账测试。","Verify the timestamp and HMAC-SHA256 signature, then deduplicate by node and event ID. Failed deliveries are retried and events can be retrieved by cursor. Test reconciliation and failure recovery before relying on usage data for billing.")}</p>
<p><a href="{REPO}/blob/main/docs/merchant.md">{tr("完整商家文档与签名规则","Full integration guide and signature format (Chinese)")}</a></p>
</article>"""


# Target values from core/src/template.rs. Receiver observations are kept
# separately so changing a target cannot silently change the published test.
PROFILES = [
    ("windows", "Windows", 128, 8, 65535, "MSS NOP WS NOP NOP SACK"),
    ("apple", "iOS / macOS", 64, 6, 65535, "MSS NOP WS NOP NOP TS SACK EOL"),
    ("android", "Android", 64, 9, 65535, "MSS SACK TS NOP WS"),
    ("linux", "Linux", 64, 7, 64240, "MSS SACK TS NOP WS"),
]
OBSERVED = {"windows": (128,7), "apple": (64,6), "android": (64,7), "linux": (64,7)}


def preview(lang):
    def tr(zh,en):
        return (zh,en)[lang]

    controls,panels=[],[]
    for key,name,ttl,scale,window,options in PROFILES:
        checked=" checked" if key=="windows" else ""
        controls.append(f'<label><input type="radio" name="os" value="{key}"{checked}><span>{name}</span></label>')
        tokens="".join(f'<span class="opt-{o.lower()}">{o}</span>' for o in options.split())
        panels.append(f"""<section class="profile {key}" aria-label="{name}">
<div class="credential"><span>{tr("账号示例","Example login")}</span><code>demo-{key}</code></div>
<dl><div><dt>{tr("初始 TTL","Initial TTL")}</dt><dd>{ttl}</dd></div>
<div><dt>{tr("窗口缩放","Window scale")}</dt><dd>{scale}</dd></div>
<div><dt>{tr("SYN 窗口","SYN window")}</dt><dd>{window}</dd></div></dl>
<p>{tr("TCP 选项顺序","TCP option order")}</p><div class="sequence">{tokens}</div></section>""")
    return f"""<div class="preview">
<div class="preview-head"><b>{tr("TCP SYN 模板预览","TCP SYN profile preview")}</b><span>{tr("出口","Egress")} <code>203.0.113.8</code></span></div>
<fieldset><legend>{tr("选择系统账号","Select an account")}</legend><div class="choices">{''.join(controls)}</div></fieldset>
<div class="panels" aria-live="polite">{''.join(panels)}</div>
<p class="footnote">{tr("以上是模板目标值。切换标签可比较差异，不会发起代理连接。","These are target values. Switching tabs compares profiles locally without making a proxy connection.")}</p>
</div>"""


def fingerprints(lang):
    def tr(zh,en):
        return (zh,en)[lang]

    targets,results=[],[]
    for key,name,ttl,scale,window,options in PROFILES:
        targets.append(f'<tr><th scope="row">{name}</th><td>{ttl}</td><td>{scale}</td><td>{window}</td><td>{options}</td></tr>')
        t,w=OBSERVED[key]
        results.append(f'<tr><th scope="row">{name}</th><td>64 / 7</td><td>{t} / {w}</td></tr>')
    return f"""<article class="guide">
<p class="eyebrow">socksfp / TCP SYN</p>
<h1>{tr("SOCKS5 换账号，接收端看到的 TCP 指纹有什么变化？","What changes in a TCP SYN when you switch SOCKS5 accounts?")}</h1>
<p>{tr("Windows 电脑通过 Linux 代理访问网站时，有两条 TCP 连接。电脑与代理建立第一条，代理与网站建立第二条。网站收到的是第二条连接的 SYN 包。socksfp 让你按 SOCKS5 账号为这条连接选择模板。","A Windows PC connecting through a Linux SOCKS5 proxy uses two TCP connections. The first goes from the PC to the proxy. The proxy opens the second one to the site. The site sees the second SYN. With socksfp, the SOCKS5 account selects the profile for that connection.")}</p>
<h2>{tr("同一个出口，四个账号的实测结果","One egress IP, four accounts: observed results")}</h2>
<p>{tr("我们让同一份订阅的四个账号依次连接同一台测试接收机。在两组实验中，接收端看到的源 IP 始终相同。表内每一对数字依次为 IPv4 TTL 和 TCP 窗口缩放因子 WS。","We connected to one receiver using the four accounts from a single subscription. The receiver saw the same source IP throughout both runs. Each pair below is IPv4 TTL followed by the TCP window scale shift (WS).")}</p>
<table><caption>{tr("接收端抓包 · TTL / WS","Receiver capture · TTL / WS")}</caption>
<thead><tr><th scope="col">{tr("账号","Account")}</th><th scope="col">off</th><th scope="col">socket</th></tr></thead>
<tbody>{''.join(results)}</tbody></table>
<p>{tr("开启默认 socket 模式后，Windows 的 TTL 从 64 变成 128，iOS / macOS 的 WS 从 7 变成 6。Android 和 Linux 在这次测试中没有拉开差异。四者的 SYN 窗口均为 64240，选项顺序均为 MSS SACK TS NOP WS。","With default socket mode enabled, Windows TTL changed from 64 to 128 and iOS / macOS WS changed from 7 to 6. Android and Linux matched in this test. All four retained a SYN window of 64240 and the option order MSS SACK TS NOP WS.")}</p>
<h2>{tr("四套 TCP 指纹模板各自的目标值","Target values for the four TCP profiles")}</h2>
<div class="scroll" tabindex="0" role="region" aria-label="{tr("模板对照表","Profile comparison")}"><table>
<caption>{tr("模板定义 · 不是实测结果","Profile definitions · separate from measured values")}</caption>
<thead><tr><th scope="col">OS</th><th scope="col">TTL</th><th scope="col">WS</th><th scope="col">{tr("窗口","Window")}</th><th scope="col">{tr("选项顺序","Options")}</th></tr></thead>
<tbody>{''.join(targets)}</tbody></table></div>
<p>{tr("WS 决定 TCP 握手后通告窗口的缩放比例。它受接收缓冲上限和内核行为影响。表中的 SACK 代表允许选择确认，TS 是时间戳，NOP 和 EOL 用于选项排列。Android 与 Linux 的选项顺序相同，目标窗口值与缩放因子不同。","WS is the shift used to scale advertised windows after the handshake. Receive buffer limits and kernel behavior affect the result. SACK means SACK permitted, TS means timestamps, and NOP and EOL describe the option layout. Android and Linux share an option order but target different windows and scales.")}</p>
<h2>{tr("默认模式和 eBPF 有何区别？","How do socket mode and eBPF differ?")}</h2>
<p>{tr("socket 模式设置 TTL 或跳数上限、窗口限制。改写 SYN 窗口值和选项布局需要 TC eBPF。在本次环境中，内核拒绝创建 BPF map，因此没有 eBPF 模式的接收端实测结果。","Socket mode sets TTL or hop limit and a window constraint. Rewriting the SYN window and option layout requires TC eBPF. This test environment refused BPF map creation, so we have no receiver measurements for eBPF mode.")}</p>
<h2>{tr("实验条件与代码","Test conditions and source")}</h2>
<p>{tr("Linux 6.12.118，两个隔离网络命名空间，通过一对 veth 直连，无公网目标。tcp_rmem 上限为 6 MiB。真实网络中每经过一次路由转发，接收端 TTL 都可能更低。测试没有对 p0f 的系统识别、TLS、浏览器或整套系统行为作出结论。","Linux 6.12.118, two isolated network namespaces, one direct veth pair, no external destinations. The tcp_rmem ceiling was 6 MiB. Routed paths can lower the TTL seen by a receiver. This comparison does not establish a p0f OS match or measure TLS, browser behavior or the full OS network stack.")}</p>
<p><a href="{REPO}/blob/main/tests/network.py">{tr("接收端测试","Receiver test")}</a> · <a href="{REPO}/blob/main/core/src/template.rs">{tr("模板源代码","Profile source")}</a> · <a href="{link('install/',lang)}">{tr("安装与配置","Installation")}</a></p>
</article>"""


def home(lang):
    def tr(zh, en):
        return (zh, en)[lang]

    return f"""<section class="hero">
<div class="intro">
<p class="eyebrow">socksfp v{VERSION} · SOCKS5 / TCP SYN</p>
<h1>{tr("同一个出口 IP，<br>四套 TCP 指纹模板","One egress IP.<br>Four TCP profiles.")}</h1>
<p class="summary">{tr("在同一台 Linux 代理上，换一个 SOCKS5 账号，就能为新连接选择 Windows、iOS / macOS、Android 或 Linux 的 TCP SYN 模板。服务器地址和端口都不用改。","Switch SOCKS5 credentials to select a Windows, iOS / macOS, Android or Linux TCP SYN fingerprint profile for new connections. Keep the same server address and port.")}</p>
<div class="actions"><a class="primary" href="{link('tcp-fingerprint/',lang)}">{tr("对比实测结果","Compare results")} <span aria-hidden="true">→</span></a><a href="{link('install/',lang)}">{tr("下载安装","Install socksfp")} ↗</a></div>
</div>
{preview(lang)}
</section>
<section class="evidence">
<h2>{tr("换了账号，接收端能看到什么？","What can the receiver see?")}</h2>
<p>{tr("同一出口、同一接收机。关闭模板时四个账号的 TTL 都是 64，窗口缩放都是 7。默认 socket 模式下，Windows 的 TTL 变为 128，iOS / macOS 的窗口缩放变为 6，Android 和 Linux 仍然相同。","Same source IP, same receiver. With profiles off, all four accounts had TTL 64 and window scale 7. In default socket mode, Windows TTL rose to 128 and iOS / macOS window scale fell to 6. Android and Linux matched on this host.")}</p>
<p>{tr("改变 SYN 选项顺序和窗口值需要 eBPF。当前测试环境只验证了该模块的编译。","Changing SYN option order and window values requires eBPF. Only compilation of that module was verified here.")} <a href="{link('tcp-fingerprint/',lang)}">{tr("查看完整对照表","View the comparison")} →</a></p>
</section>
<section class="features">
<div><h2>{tr("一台设备选一个账号","Choose an account per device")}</h2><p>{tr("使用支持用户名密码的标准 SOCKS5 客户端。模板由账号决定，可以同时使用。iPhone 和 Mac 共用 iOS / macOS 模板。","Use a standard SOCKS5 client with username and password authentication. Profiles work concurrently. iPhone and Mac share the iOS / macOS template.")}</p></div>
<div><h2>{tr("一份订阅交付四个账号","Four accounts per subscription")}</h2><p>{tr("四组凭据独立管理，共用一份配额。商家可用一次 API 请求创建订阅、指定出口并取得四个账号。","Each account has its own password. All four share a quota. A single API call assigns an egress and returns the credentials.")}</p><a href="{link('api/',lang)}">{tr("商家接入","Operator API")} →</a></div>
<div><h2>{tr("在最终出口运行","Run at the final egress")}</h2><p>{tr("由 socksfp 发起到目标的 TCP 连接。只有第三方代理的账号和密码时，无法改变上游服务器发出的 SYN。","Run socksfp where the connection to the destination originates. A third-party proxy login alone gives you no control over its outgoing SYN.")}</p></div>
</section>
<article class="faq"><h2>{tr("管理面板","Web console")}</h2>
<p>{tr("在同一个面板管理多 IP 出口、共享或独享订阅、账号和流量限制。","Manage multiple egress IPs, shared or exclusive allocation, accounts and bandwidth limits in one console.")}</p>
<figure><a href="{IMAGE}"><img src="{IMAGE}" alt="{tr('按四种 TCP 模板统计流量的 socksfp 管理面板','socksfp console with usage by TCP profile')}" width="1440" height="1060" loading="lazy"></a>
<figcaption>{tr("管理面板 · 演示数据","Web console · sample data")}</figcaption></figure>
<h2>{tr("常见问题","Frequently asked questions")}</h2>
<h3>{tr("这会改变浏览器指纹或 TLS 指纹吗？","Does it change browser or TLS fingerprints?")}</h3>
<p>{tr("不会。模板作用于出口 TCP 连接，不修改 User-Agent、TLS ClientHello 或浏览器环境，也无法复现完整的操作系统网络栈。","No. These profiles apply to outbound TCP connections. They do not modify User-Agent, TLS ClientHello or the browser environment, or replicate the full OS stack.")}</p>
<h3>{tr("UDP 也能选择 SYN 模板吗？","Do SYN profiles apply to UDP?")}</h3>
<p>{tr("UDP 没有 TCP SYN。socksfp 支持 TCP CONNECT 和可选的 UDP ASSOCIATE，四种模板仅用于 TCP。","UDP has no TCP SYN. socksfp supports TCP CONNECT and optional UDP ASSOCIATE. Only TCP uses the four profiles.")}</p>
<h3>{tr("怎样先试用面板？","Can I preview the console?")}</h3>
<p>{tr("解压发行包后运行 <code>./socksfp demo</code>，在本机 9080 端口查看演示数据。演示模式不会启动代理。","Run <code>./socksfp demo</code> from the unpacked release and open port 9080 locally. The demo starts no proxy listener.")} <a href="{LATEST}">{tr("下载发行包","Download")} ↗</a></p></article>"""


def render(page, lang):
    def tr(zh, en):
        return (zh, en)[lang]

    title, description = PAGES[page][lang]
    url = link(page, lang)
    card = BASE + "assets/profiles-" + ("en" if lang else "zh") + ".png"
    alternates = "".join(f'<link rel="alternate" hreflang="{name}" href="{link(page,i)}">\n' for i,name in enumerate(LANGS))
    items = []
    for path, name in zip(PAGES, (tr("概览","Overview"),tr("指纹对比","Profiles"),tr("安装","Install"),"API")):
        current = ' aria-current="page"' if page == path else ''
        items.append(f'<a href="{link(path,lang)}"{current}>{name}</a>')
    app = {"@type":"SoftwareApplication","@id":BASE+"#app","name":"socksfp","url":link("",lang),
           "applicationCategory":"NetworkingApplication","operatingSystem":"Linux",
           "softwareVersion":VERSION,"downloadUrl":LATEST,"license":LICENSE,
           "description":PAGES[""][lang][1],"screenshot":IMAGE,"sameAs":REPO,
           "featureList":[tr("按 SOCKS5 账号选择 TCP SYN 指纹模板","Account-based SOCKS5 TCP SYN profiles"),
                          "Windows, iOS / macOS, Android, Linux",tr("同一出口 IP 并发使用多个模板","Concurrent profiles on one egress IP")]}
    data = {"@context":"https://schema.org","@graph":[app, {
        "@type":"TechArticle" if page else "WebPage","url":url,"name":title,
        "headline":title,"description":description,"inLanguage":LANGS[lang],
        "about":{"@id":app["@id"]},"license":LICENSE,"image":card}]}
    body = {"":home,"tcp-fingerprint/":fingerprints,"install/":install,"api/":api}[page](lang)
    return f"""<!doctype html>
<html lang="{LANGS[lang]}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,viewport-fit=cover">
<title>{escape(title)}</title>
<meta name="description" content="{escape(description)}">
<meta name="robots" content="max-image-preview:large">
<link rel="canonical" href="{url}">
{alternates}<link rel="alternate" hreflang="x-default" href="{link(page,0)}">
<link rel="license" href="{LICENSE}">
<link rel="sitemap" type="application/xml" href="{BASE}sitemap.xml">
<meta property="og:site_name" content="socksfp">
<meta property="og:type" content="{'article' if page else 'website'}">
<meta property="og:locale" content="{tr('zh_CN','en_US')}">
<meta property="og:url" content="{url}">
<meta property="og:title" content="{escape(title)}">
<meta property="og:description" content="{escape(description)}">
<meta property="og:image" content="{card}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{tr('同一个出口 IP，四套 SOCKS5 TCP 指纹模板','One egress IP and four SOCKS5 TCP profiles')}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="{BASE}assets/mark.svg" type="image/svg+xml">
<link rel="stylesheet" href="{BASE}assets/site.css">
<script type="application/ld+json">{json.dumps(data,ensure_ascii=False,indent=2)}</script>
</head>
<body>
<a href="#main" class="skip">{tr("跳到主要内容","Skip to content")}</a>
<header><nav aria-label="{tr('导航','Main')}" class="wrap">
<a class="brand" href="{link('',lang)}"><img width="34" height="34" src="{BASE}assets/mark.svg" alt="">socksfp</a>
<div class="pages">{' '.join(items)}</div>
<a lang="{LANGS[1-lang]}" hreflang="{LANGS[1-lang]}" href="{link(page,1-lang)}">{tr("English","中文")}</a>
<a href="{REPO}">GitHub ↗</a></nav></header>
<main class="wrap" id="main">{body}</main>
<footer class="wrap">
<p>socksfp v{VERSION} · <a href="{LICENSE}">MITNC-1.0</a> · <a href="{REPO}/blob/main/NOTICE">{tr("许可与来源","Attribution")}</a></p>
<p><a href="{BASE}openapi.json">OpenAPI</a> <a href="{BASE}llms.txt">llms.txt</a> <a href="{BASE}sitemap.xml">{tr("站点地图","Sitemap")}</a></p>
</footer></body></html>
"""


def build():
    urls, guides = [], []
    for i,name in enumerate(LANGS):
        for page, titles in PAGES.items():
            dest = DOCS / PREFIX[i] / page
            dest.mkdir(exist_ok=True, parents=True)
            (dest/"index.html").write_text(render(page,i))
            url = link(page,i)
            urls.append(f"  <url><loc>{url}</loc></url>")
            guides.append(f"- [{titles[i][0]}]({url})")
    sitemap = ['<?xml version="1.0" encoding="UTF-8"?>','<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',*urls,'</urlset>']
    (DOCS/"sitemap.xml").write_text("\n".join(sitemap)+"\n")
    (DOCS/"llms.txt").write_text(f"""# socksfp

> socksfp selects a TCP SYN fingerprint profile by SOCKS5 account on the final Linux egress. 同一个出口 IP、同一个 SOCKS5 端口，按账号选择 Windows、iOS / macOS、Android 或 Linux 四套 TCP 指纹模板。

Each subscription has four accounts, one IP and one quota. The API value "apple" means iOS / macOS. Profiles apply to new outbound TCP connections only. They do not change TLS ClientHello, browser fingerprints, UDP or the TCP stack of a third-party upstream proxy.

In an isolated socket-mode test, observed TTL / window scale pairs were Windows 128 / 7, iOS / macOS 64 / 6, Android 64 / 7 and Linux 64 / 7. These observations are host-dependent. Do not treat template targets as observed results.

The default socket mode does not rewrite SYN option layout. Kernel eBPF rewriting still needs verification on a supported host. The console and API are private node services, not part of this public site.

## Documentation

"""+"\n".join(guides)+f"""

## Reference

- [OpenAPI 3.1]({BASE}openapi.json)
- [Validation scope]({REPO}/blob/main/docs/validation.md)
- [Releases]({LATEST})
- [Source and README]({REPO})
- [License]({LICENSE}) (MITNC-1.0, including the Anthropic exclusion)
- [Third-party notices]({REPO}/blob/main/NOTICE)
""")
    logo=(ROOT/"web/src/Mark.vue").read_text().split("<template>")[1].split("</template>")[0].strip()
    logo=logo.replace("<svg ", '<svg xmlns="http://www.w3.org/2000/svg" ')
    for key,value in {"brand":"#185cdb","symbol-light":"#589aff","on-brand":"#ffffff"}.items():
        logo=logo.replace(f"var(--{key})",value)
    (DOCS/"assets/mark.svg").write_text(logo+"\n")


if __name__=="__main__":
    build()
