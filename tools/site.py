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
        ("socksfp – Linux 多出口 SOCKS5 代理服务器与 Web 管理面板",
         "用 Rust 编写的自托管 SOCKS5 服务端。在一台 Linux 主机上管理多个出口 IP，为每份订阅分配四个账号，统一设置限速和流量额度。"),
        ("socksfp – Multi-IP SOCKS5 proxy server for Linux",
         "Manage source IPs, SOCKS5 credentials, bandwidth limits and traffic quotas from a self-hosted Rust server with an embedded web console and REST API."),
    ),
    "install/": (
        ("如何在 Linux 安装 socksfp 并配置多个 SOCKS5 出口 IP",
         "下载 Linux x86_64 安装包，校验 SHA-256，试用面板或安装 systemd 服务，添加本机 IP，检查监听地址、订阅和 TCP 模板。"),
        ("Install socksfp on Linux and assign SOCKS5 source IPs",
         "Verify the Linux x86_64 archive, start the local demo or install the systemd service, then assign IP addresses and verify subscription limits."),
    ),
    "api/": (
        ("socksfp 商家接入指南 – SOCKS5 订阅 API、配额与 Webhook",
         "从订单系统开通 SOCKS5 订阅，用幂等键避免重复续期，核对按月用量，预检批量迁移并验证 Webhook。含 OpenAPI 3.1 接口文件。"),
        ("socksfp REST API for SOCKS5 subscriptions and webhooks",
         "Provision accounts, renew subscriptions and migrate existing users with idempotent requests. Includes webhook verification, quota rules and an OpenAPI 3.1 contract."),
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


def home(lang):
    def tr(zh, en):
        return (zh, en)[lang]

    return f"""<section class="hero">
<div class="intro">
<p class="eyebrow">socksfp v{VERSION} · Rust / Linux</p>
<h1>{tr("一台 SOCKS5 服务器，<br>管理多个出口 IP","One SOCKS5 server,<br>multiple source IPs")}</h1>
<p class="summary">{tr("把用户的订阅绑定到指定 IP。每份订阅有四个独立账号，合用一份流量额度。用内置 Web 面板查看用量，或让订单系统通过 API 开通和续期。","Bind each subscription to a local IP. Four credentials share one allowance. Track usage in the built-in web console or provision accounts from your billing system via the REST API.")}</p>
<div class="actions"><a class="primary" href="{link('install/',lang)}">{tr("安装指南","Get started")} <span aria-hidden="true">→</span></a><a href="{LATEST}">{tr("下载 Linux 版","Linux releases")} ↗</a></div>
</div>
<figure><a href="{IMAGE}"><img src="{IMAGE}" alt="{tr('socksfp 管理面板，包含出口状态、流量趋势、模板用量和到期订阅','socksfp console with egress capacity, traffic, profile usage and expiring subscriptions')}" width="1440" height="1060" fetchpriority="high"></a>
<figcaption>{tr("管理面板 · 演示数据","Web console · sample data")}</figcaption></figure>
</section>
<section class="features">
<div><h2>{tr("按订阅分配 IP","Assign IPs by subscription")}</h2><p>{tr("同一用户可以拥有多个订阅。出口容量设为 1 即为独享，提高容量即可共享。暂停和到期会保留名额，释放后才能重新分配。","Give a user multiple subscriptions. Set capacity to one for exclusive allocation, or raise it to share an IP. Paused or expired subscriptions keep their slot until release.")}</p></div>
<div><h2>{tr("分开凭据，合并计量","Separate credentials, one quota")}</h2><p>{tr("Windows、Apple、Android 和 Linux 各有一组凭据。可单独重置密码，四个账号共用本订阅的带宽、并发和流量额度。","Windows, Apple, Android and Linux credentials can be reset separately. The four accounts share the subscription’s bandwidth, concurrency and traffic limits.")}</p></div>
<div><h2>{tr("接入已有订单系统","Connect a billing system")}</h2><p>{tr("通过 REST API 开通订阅、续期和加量。幂等键避免重复操作，通过 Webhook 接收到期和额度事件。","Use the REST API for provisioning, renewals and top-ups. Idempotency keys prevent duplicate operations. Webhooks report expiration and quota events.")}</p><a href="{link('api/',lang)}">{tr("阅读接入指南","Explore the API")} →</a></div>
</section>
<article class="faq"><h2>{tr("常见问题","Frequently asked questions")}</h2>
<h3>{tr("一张网卡能作为多个 SOCKS5 出口吗？","Can one network interface serve multiple egress IPs?")}</h3>
<p>{tr("可以。将本机已有的不同 IP 分别配置为出口，再按订阅绑定。服务不会自动创建地址或修改系统路由。出口不可用时，节点会拒绝新连接。","Yes. Register each address already assigned to the interface as an egress and assign it to a subscription. The server does not add addresses or change routing. An unavailable egress rejects new connections.")}</p>
<h3>{tr("TCP 指纹模板会改变什么？","What does a TCP fingerprint profile change?")}</h3>
<p>{tr("默认 socket 模式设置 TTL 或跳数上限和窗口限制。改变 SYN 选项布局需要启用 eBPF，并在支持的主机验证。模板无法复现完整操作系统网络栈，也无法改变第三方上游代理发出的 TCP 连接。","Socket mode sets the TTL or hop limit and constrains the window. Changing the SYN option layout requires eBPF and verification on a supported host. A profile cannot reproduce an entire network stack or change connections made by a third-party upstream proxy.")}</p>
<h3>{tr("支持 UDP 吗？","Does socksfp support UDP?")}</h3>
<p>{tr("支持 TCP CONNECT 和按订阅开启的 UDP ASSOCIATE。UDP 无 TCP SYN。当前不支持 BIND 或 UDP 分片。","It supports TCP CONNECT and optional UDP ASSOCIATE per subscription. UDP has no TCP SYN. BIND and fragmented UDP requests are unsupported.")}</p>
<h3>{tr("能先试用面板吗？","Can I try the console locally?")}</h3>
<p>{tr("解压发行包后运行 <code>./socksfp demo</code>，在本机 9080 端口查看临时示例数据。演示模式不开放代理服务。","Unpack a release and run <code>./socksfp demo</code> to preview sample data locally on port 9080. This mode starts no proxy listener.")}</p></article>"""


def render(page, lang):
    def tr(zh, en):
        return (zh, en)[lang]

    title, description = PAGES[page][lang]
    url = link(page, lang)
    alternates = "".join(f'<link rel="alternate" hreflang="{name}" href="{link(page,i)}">\n' for i,name in enumerate(LANGS))
    items = []
    for path, name in zip(PAGES, (tr("概览","Overview"),tr("安装","Install"),"API")):
        current = ' aria-current="page"' if page == path else ''
        items.append(f'<a href="{link(path,lang)}"{current}>{name}</a>')
    app = {"@type":"SoftwareApplication","@id":BASE+"#app","name":"socksfp","url":link("",lang),
           "applicationCategory":"NetworkingApplication","operatingSystem":"Linux",
           "softwareVersion":VERSION,"downloadUrl":LATEST,"license":LICENSE,
           "description":PAGES[""][lang][1],"screenshot":IMAGE,"sameAs":REPO}
    data = {"@context":"https://schema.org","@graph":[app, {
        "@type":"TechArticle" if page else "WebPage","url":url,"name":title,
        "headline":title,"description":description,"inLanguage":LANGS[lang],
        "about":{"@id":app["@id"]},"license":LICENSE,"image":IMAGE}]}
    body = {"":home,"install/":install,"api/":api}[page](lang)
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
<meta property="og:image" content="{IMAGE}">
<meta property="og:image:width" content="1440">
<meta property="og:image:height" content="1060">
<meta property="og:image:alt" content="{tr('socksfp 管理面板演示','socksfp console with sample data')}">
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

> Self-hosted Rust SOCKS5 server for Linux. One subscription binds one user to one local egress. Four credentials share a quota. 本机多出口 SOCKS5 服务端，支持流量额度、Web 面板及商家 API。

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
