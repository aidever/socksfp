# 复核方法

以下命令在 socksfp 项目根目录执行。测试不要求访问外部目标站点。

| 命令 | 检查内容 |
| --- | --- |
| make web | 锁定前端依赖、Vue 类型检查、生成嵌入文件 |
| cargo fmt --all --check | Rust 源码格式 |
| cargo clippy --workspace --all-targets --all-features --locked -- -D warnings | 所有编译特性的静态检查，需 clang |
| cargo test --workspace --all-features --locked | 模板编码、协议边界、跨周期、订单、额度、事件和并发分配 |
| cargo build --locked | 编译本地测试程序 |
| python3 tests/node.py | 无演示数据的正式模式、未授权访问、CLI、文档示例、备份恢复 |
| node web/tests/first-run.mjs | 浏览器登录、空白节点开通、备注修改保留到期秒数、退出登录 |
| bash tests/install.sh | 暂存目录安装、配置保留、二进制回退和卸载，不调用宿主机 systemctl |
| bash tests/browser.sh | 临时演示节点的八个页面、键盘、表单、批量迁入、密钥、订阅生命周期、移动端及 axe 检查 |
| TEST_UNPRIVILEGED=1 python3 tests/network.py socket | 两个隔离网络空间之间的真实 SOCKS5 TCP/UDP 连接，代理进程降为普通用户 |

用环境变量 SOCKSFP_BIN 指定其他二进制，如 target/release/socksfp。浏览器测试默认查找 /usr/bin/chromium，可通过 CHROMIUM 覆盖。SCREENSHOTS 控制截图保存位置。源码仓库下的 GitHub Actions 文件在将本目录作为独立仓库根目录时生效。

## 网络验证

网络测试需 Linux、Python 3、iproute2、unshare，以及新建网络命名空间和读取实验链路帧的权限。测试新建两个临时网络空间，中间只连接一对 veth，没有默认路由。测试地址只存在于这条隔离链路。脚本检查服务启动、HTTP 幂等、标准 SOCKS5 用户名密码、内网拒绝、TCP 回显、UDP 关联、源 IP、接收端 TTL、并发限制、出口切换、Webhook 签名与重试、重启后计量、限速、凭据轮换和释放。结束后销毁临时环境。

如有支持 eBPF 的专用测试机，可在 cargo build --features ebpf 后单独执行 python3 tests/network.py ebpf。该测试需要运行进程具备合法加载 TC、创建 BPF map 和使用相关辅助函数的权限，不设置 TEST_UNPRIVILEGED。它还核对接收端 SYN 选项与内核计数。普通模式的 TTL 和回显检查不能替代此步骤。

## 本次本地验证边界

当前环境允许隔离网络与普通套接字测试，拒绝创建 BPF map，返回 Operation not permitted。已验证模板编码和 BPF 目标文件编译，未验证内核实际改写。未在公网、真实住宅网络、ARM64、动态拨号、多上游网关、生产计费或真实 systemd 主机上验收。发布包按测试所在 Linux x86_64 构建，要求 glibc ≥ 2.34，未进行跨发行版兼容认证。

示例数据只在 demo 命令中创建，不能用作性能或用户效果依据。普通模式在受控 veth 上的测试不能预测真实供应商网络上的行为。

## 公开文档站

GitHub Pages 发布 main 分支的 docs 目录。只放公开资料和演示截图，不能将节点数据、日志或本机配置放入该目录。页面生成需要 Python 3.11 以上，使用仓库根目录的 Cargo.toml 读取当前版本。改动接口或文档后运行以下命令。

```sh
python3 tools/spec.py
python3 tools/site.py
node web/tests/site.mjs
```

最后一条命令需要先安装 web 的 npm 依赖和 Chromium。测试从 sitemap.xml 读取页面，禁用页面脚本，用本地文件响应所有请求，检查标题、摘要、规范网址、语言链接、结构化数据、文档索引和窄屏布局。这项测试不能证明搜索引擎已抓取或收录。

## TCP SYN 对照实验

对同一份订阅的四个账号各建立一条 TCP 连接，保持出口 IP、目标地址和端口不变。接收端直接读入站 IPv4 SYN 的 TTL、窗口值、窗口缩放因子及选项编号。以下记录来自 Linux 6.12.118，两个网络命名空间使用 veth 直连，tcp_rmem 上限 6291456 字节。只在拥有权限的隔离测试环境复测。

```sh
TEST_UNPRIVILEGED=1 python3 tests/network.py off
TEST_UNPRIVILEGED=1 python3 tests/network.py socket
```

| 账号 | 关闭模板的 TTL / WS | 默认模式的 TTL / WS |
| --- | --- | --- |
| Windows | 64 / 7 | 128 / 7 |
| iOS / macOS | 64 / 7 | 64 / 6 |
| Android | 64 / 7 | 64 / 7 |
| Linux | 64 / 7 | 64 / 7 |

本次两种模式下，四个账号的窗口均为 64240，选项都是 2、4、8、1、3（MSS、SACK Permitted、Timestamp、NOP、Window Scale）。WS 受内核和接收缓冲区等条件影响。受限的测试环境未能加载 eBPF，不能据此认定四套完整模板均已生效，也未测试 p0f 识别结果。

站点首页和对照页的目标值来自 `core/src/template.rs`。修改模板时同步核对 `tools/site.py` 中的 PROFILES、两份 README 与测试期望。实测表单独保留，只有在复测后才更新。运行 `node web/tests/share-preview.mjs` 可从首页模板生成中英文分享图，发布前需肉眼检查文字和数值。
