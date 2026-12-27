# SOCKS5 商家接入 · 一份订阅交付四个 TCP 指纹模板

每次创建订阅，节点返回四个独立账号。Windows、iOS / macOS、Android、Linux 对应的 API 值为 `windows`、`apple`、`android`、`linux`。iPhone 和 Mac 共用一套模板。向客户展示 iOS / macOS，保留返回的用户名和 `profile` 值，避免旧配置失效。

订单系统负责客户、套餐、支付及续费决策。每个 socksfp 节点独立保存账号和用量，并作为本节点出口的分配依据。跨节点的订单路由由商家维护。同一笔操作固定发向同一节点。

## 接入步骤

1. 管理员添加节点已具备的出口，设置容量和资源池标签。容量 1 为独享，2 以上共享。暂停或到期后仍占位。只有释放操作会永久停用四个账号并腾出容量。
2. 管理面板 → 商家接入 → 创建 API 密钥。选择业务操作或只读。令牌只展示一次。不要把管理令牌或业务令牌发给终端客户。
3. 通过本机请求或受保护的管理通道访问 /api/v1。默认管理端口为 9080。不同节点独立发放令牌。只读权限可读节点所有用户、用量和来源地址。业务操作权限还可管理所有用户、订阅、账号和查看凭据。仅管理员可管理出口、密钥、整批迁移、强制断开和事件补发。一个节点只有一个信任域，不能供相互不信任的多个商家共管。
4. 遇到超时，用原幂等键及同一请求体重试，或用外部订单号查找已有订阅。不要直接在其他节点重复下单。

## 单笔订单

将令牌注入受保护的环境变量 `SOCKSFP_TOKEN`。以下示例使用虚构用户和订单，假设已存在“亚太”共享资源池。响应含连接凭据，请在私有终端执行，避免写到应用日志中。

```sh
base=http://127.0.0.1:9080/api/v1
curl -fsS "$base/subscriptions" \
  -H "Authorization: Bearer $SOCKSFP_TOKEN" \
  -H 'Content-Type: application/json' \
  -H 'Idempotency-Key: open-O-1001' \
  --data '{
    "external_id":"O-1001",
    "user":{"name":"林青","external_id":"C-1001"},
    "pool":"亚太","mode":"shared",
    "quota_bytes":100000000000,"cycle":"monthly",
    "up_mbps":20,"down_mbps":50,"max_connections":200,
    "allow_udp":false,"expires_at":1893456000
  }'
```

响应的 id 是订阅 ID。accounts 数组有四个 username、password、profile 组合。listen 是节点本地入口。配置了 advertised 时，请向客户交付该外部入口。出口的 public_ip 并非 SOCKS5 入口。

- user 可替换为 user_id。如果 user.external_id 已存在，将关联该用户并保留原用户资料，不覆盖管理员修改。
- pool 可替换为 egress_id，二选一。按池分配优先当前订阅数较少的合格出口，同数时优先较小的 ID。mode 可取 shared 或 exclusive。绑定后不会静默切换。
- external_id 分别在用户、订阅和出口表内唯一。释放后保留记录。重复使用同一个订单 ID 会冲突。
- Idempotency-Key 在本节点全局唯一，使用业务动作与流水号拼接。续期和加量必须提供。相同键重放的响应含 replayed=true。开通重放只返回当前有效凭据，已释放则不再返回账号。密钥创建重放不会再次显示令牌。
- 额度、带宽、并发的 0 均表示该层不限制。额度按十进制字节计，上下行合并。可选 allow_from 为逗号分隔的来源 CIDR。
- 时间均为 UTC Unix 秒，expires_at 为 0 表示永久。daily、monthly、never 分别按 UTC 自然日、自然月和永不重置计量。周期变化时已有会话会被关闭，客户端重连后使用新额度。

## 维护订单

| 请求 | 用途 |
| --- | --- |
| GET /subscriptions?external_id=O-1001 | 查询订阅 ID 及当前版本 |
| GET /subscriptions/1/credentials | 获取四个账号，写入查看事件 |
| POST /subscriptions/1/renew | 传入 {"days":30}，从原到期时间和当前时间的较晚者起算 |
| POST /subscriptions/1/topup | 传入 {"bytes":10000000000}，增加当期可用额度 |
| POST /subscriptions/1/transfer | 传入 {"egress_id":2}，保留账号和已用额度 |
| POST /subscriptions/1/suspend | 暂停并断开连接 |
| POST /subscriptions/1/resume | 取消手工暂停，其他限制仍然生效 |
| POST /subscriptions/1/release | 永久释放，无法恢复 |
| GET /events?after=10 | 查询 ID 大于 10 的事件，每批最多 200 条 |
| GET /traffic?hours=24 | 有用量的小时汇总，缺失小时为零 |

PATCH 和订阅变更请求可以携带当前 version 以拒绝过期更新。修改策略、续期、加量会断开受影响连接。更换出口按转发时的出口分别记账。常见响应包括 401 令牌无效、403 权限不足、404 资源不存在、409 冲突、422 参数无效。节点健康见 GET /system/health。Prometheus 使用站点根路径 /metrics，要求相同的 Bearer 认证。

[完整契约](openapi.json) 由 `python3 tools/spec.py` 生成，通过 /openapi.json 下载。

## 批量迁移

仅管理员可调用 POST /import/preview 和 POST /import。两个接口接收相同 JSON，最多 200 份，HTTP 请求不超过 512 KiB。

```json
{
  "orders": [
    {
      "name": "迁入订单 02",
      "external_id": "O-1002",
      "user": {"name":"林青","external_id":"C-1001"},
      "egress_id": 1,
      "quota_bytes": 100000000000,
      "carry_bytes": 27000000000
    }
  ]
}
```

预检在事务中执行相同校验，返回分配结果后回滚。预检不预留容量。确认时保留预检的 egress_id 并去掉 pool，避免自动分配到其他出口。面板已执行此步骤。正式导入任意一行失败整批回滚。成功响应的 result 是按输入顺序排列的订阅 ID。

carry_bytes 表示迁入时本期已用流量，只计入订阅当前周期。它不会写入四个新账号和本机出口的实测流量，跨期后失效。可在每行加入 legacy 对象，用 profile、username、password 绑定一个原账号，另三个凭据随机生成。仅凭旧系统不兼容的摘要无法迁入原密码。不要把含原密码的文件提交到版本库。

如果原服务仍在变化，先在不同端口核对，再暂停旧系统写入并对齐最终计量。保留原数据及回退窗口。新旧系统不可同时独立销售同一组独享出口。

## Webhook

在节点配置文件顶层填写固定 HTTPS 回调地址 webhook。签名密钥保存在数据目录的 webhook.key。请将密钥通过受保护的方式交给接收方。投递端不跟随重定向。除本机测试外禁止使用 HTTP。

- 请求头 X-Socksfp-Timestamp 是本次发送时的 Unix 秒。
- X-Socksfp-Signature 为 HMAC-SHA256 的无填充 base64url，密钥为文件去掉末尾换行后的 ASCII 文本。签名内容按字节拼接时间戳、一个英文句点和原始 JSON 请求体。
- 接收端先校验签名与时间窗口，再按节点和事件 ID 去重。持久化成功后返回 2xx。不要依赖投递顺序。
- 发送失败按 2、4、8 秒等间隔重试，累计 10 次失败后可手工补发。配置回调前产生的历史事件默认只留在本地。商家定期用 GET /events?after=... 对账，可补回重启或回调失败时的缺口。
- 资源状态类事件按约 10 秒轮询，预警阈值为当期额度的 90%，到期提醒阈值为 72 小时。事件反映轮询观察到的状态，短暂的中间状态可能没有通知。
- 首次部署不要直接接到真实订单。用沙盒接收端验证重复开通、超额、暂停、换出口、签名校验及重试。订单和计费账本仍由商家持有。

## 计量口径

节点在接收有效载荷、准备写向对端时扣量，不计算代理协议头。写入对端失败的已接收载荷仍可能计入。TCP 最后一次传输会按剩余额度截断，UDP 不拆分数据报。带宽在订阅与出口两个层级分别约束，不保证各连接之间的公平排队。

内存计数通常每秒写入 SQLite，读取用量及连接准入也会触发写入。异常终止可能遗失尚未落盘的增量，磁盘阻塞与队列积压会影响这个窗口。不得把 1 秒理解为丢失上限。未建立商业结算误差保证，正式使用前需按实际负载压测、模拟断电并对账。
