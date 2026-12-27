<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  Search,
  RefreshCw,
  ChevronRight,
  ChevronLeft,
  Download,
  BookOpen,
  FileInput,
  KeyRound,
  CirclePause,
  CirclePlay,
  Server,
  TriangleAlert,
} from '@lucide/vue'
import {
  page,
  query,
  filter,
  data,
  admin,
  canEdit,
  scope,
  profileNames,
  open,
  go,
  bytes,
  date,
  states,
  relative,
  describe,
  pools,
  api,
  refresh,
  notice,
  type Sub,
  type Exit,
  type Person,
} from './model'
import Status from './Status.vue'
import Trend from './Trend.vue'

const matches = (...values: unknown[]) =>
  !query.value.trim() ||
  values.some((v) =>
    String(v ?? '')
      .toLowerCase()
      .includes(query.value.trim().toLowerCase()),
  )
const exits = computed(() =>
  data.value.egresses.filter(
    (e) =>
      matches(e.name, e.local_ip, e.public_ip, e.interface, e.pool, e.external_id) &&
      (!filter.value || e.pool === filter.value),
  ),
)
const users = computed(() => data.value.users.filter((u) => matches(u.name, u.note, u.external_id)))
const owned = (id: number) => data.value.subscriptions.filter((s) => s.user_id === id && !s.released_at)
function valid(s: Sub) {
  if (filter.value === 'soon')
    return s.expires_at > data.value.health.time && s.expires_at - data.value.health.time <= 604800
  if (!filter.value) return !s.released_at
  return s.state === filter.value
}
const subs = computed(() =>
  data.value.subscriptions.filter(
    (s) =>
      valid(s) &&
      matches(
        s.name,
        s.note,
        s.user,
        s.egress,
        s.external_id,
        ...data.value.accounts.filter((a) => a.subscription_id === s.id).map((a) => a.username),
      ),
  ),
)
const conns = computed(() =>
  data.value.connections.filter((c) => matches(c.peer, c.username, c.profile, c.protocol)),
)
const accountTraffic = computed(() =>
  data.value.accounts
    .filter((a) => matches(a.username, profileNames[a.profile], subName(a.subscription_id)))
    .sort((a, b) => b.up + b.down - a.up - a.down),
)
const count = computed(
  () =>
    ({
      egresses: exits.value.length,
      users: users.value.length,
      subscriptions: subs.value.length,
      connections: conns.value.length,
      traffic: accountTraffic.value.length,
      developer: data.value.events.length,
      overview: 0,
      settings: 0,
    })[page.value],
)
const current = ref(0)
const size = 15
watch([filter, query], () => (current.value = 0))
watch(count, (n) => (current.value = Math.max(0, Math.min(current.value, Math.ceil(n / size) - 1))))
function slice<T>(items: T[]) {
  return items.slice(current.value * size, (current.value + 1) * size)
}
function subName(i: number) {
  return data.value.subscriptions.find((s) => s.id === i)?.name
}
function details(s: Sub) {
  open('detail', s.id)
}
const error = ref('')
async function toggle(type: string, r: Exit | Person) {
  try {
    await api(type + '/' + r.id, 'PATCH', { version: r.version, enabled: !r.enabled }, crypto.randomUUID())
    await refresh()
    notice(r.enabled ? '已停用，可随时重新启用' : '已启用')
  } catch (e) {
    error.value = (e as Error).message
  }
}
const tab = ref('keys')
function download() {
  const file = new Blob(
    [
      JSON.stringify(
        accountTraffic.value.map(({ username, profile, up, down, subscription_id }) => ({
          username,
          profile,
          up,
          down,
          subscription_id,
        })),
        null,
        2,
      ),
    ],
    { type: 'application/json' },
  )
  const link = document.createElement('a')
  link.download = 'socksfp-usage.json'
  link.href = URL.createObjectURL(file)
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 2000)
}
const pagesLabel = (p: string) =>
  (({ users: '用户', subscriptions: '订阅', egresses: '出口', traffic: '流量', connections: '连接' })[p] ||
    '数据') + '表格'
const endpoint = location.origin + '/api/v1'
const labels: Record<string, string> = {
  delivered: '已送达',
  local: '仅本地',
  pending: '等待重试',
  failed: '失败',
}
const h = computed(() => data.value.health)
</script>
<template>
  <p v-if="error" class="error" role="alert">{{ error }}</p>
  <Trend v-if="page === 'traffic'" class="wide" />
  <section v-if="page === 'settings'" class="panel settings">
    <h2>节点信息</h2>
    <dl>
      <dt>当前访问</dt>
      <dd>{{ scope }} · {{ h.demo ? '本地演示，所有更改仅保存在内存' : '正式节点' }}</dd>
      <dt>服务版本</dt>
      <dd>socksfp v{{ h.version }}</dd>
      <dt>SOCKS5 监听</dt>
      <dd>{{ h.demo ? '演示模式未启用代理' : h.listen.join('、') }}</dd>
      <dt>对外连接地址</dt>
      <dd>{{ h.advertised || '沿用监听地址' }}</dd>
      <dt>节点并发上限</dt>
      <dd>{{ h.max_sessions }}</dd>
      <dt>计量状态</dt>
      <dd>{{ h.meter_ok ? '正常' : '持久化异常，暂停新连接' }}</dd>
      <dt>计量周期</dt>
      <dd>UTC 自然日或自然月，上传与下载合计，1 GB = 10⁹ B</dd>
      <dt>节点时间</dt>
      <dd>{{ date(h.time, true) }} UTC</dd>
    </dl>
    <h2>TCP 模板</h2>
    <dl>
      <dt>运行模式</dt>
      <dd>
        {{
          h.profiles === 'ebpf'
            ? 'eBPF 已挂载'
            : h.profiles === 'socket'
              ? 'Socket · 未改写 SYN 选项布局'
              : '未启用'
        }}
      </dd>
      <dt>接收缓冲上限</dt>
      <dd>{{ h.tcp_rmem ? bytes(h.tcp_rmem) : '未知' }}</dd>
      <template v-for="(hook, nic) in h.hooks" :key="nic"
        ><dt>{{ nic }}</dt>
        <dd>
          已标记 {{ hook.marked }} · 已改写 {{ hook.rewritten }} · 解析失败 {{ hook.parse_fail }}
        </dd></template
      >
    </dl>
    <p class="hint"><TriangleAlert :size="17" />监听地址和网络权限由节点配置文件管理。修改后重启服务生效。</p>
  </section>
  <template v-else-if="page === 'developer'">
    <section class="panel integration">
      <div class="row heading">
        <h2>节点 API</h2>
        <a class="btn" href="/openapi.json" download="socksfp-openapi.json"><BookOpen :size="16" />OpenAPI</a>
      </div>
      <code>{{ endpoint }}</code>
      <p>
        使用 Bearer 令牌访问。开通、续期和加量时，按业务流水传入唯一的
        <code>Idempotency-Key</code>。重试使用相同键与请求体。
      </p>
      <div class="row wrap">
        <Status :value="h.webhook ? 'active' : 'disabled'">{{
          h.webhook ? 'Webhook 已配置' : 'Webhook 未配置'
        }}</Status>
        <button v-if="admin" class="btn" @click="open('import')"><FileInput :size="16" />导入订单</button>
      </div>
      <details>
        <summary>开通订阅示例</summary>
        <p>请求 <code>POST /subscriptions</code>，将以下标识替换为业务数据。</p>
        <pre>{{
          JSON.stringify(
            {
              user: { external_id: 'C-10001', name: '林青' },
              egress_id: data.egresses[0]?.id || 1,
              external_id: 'O-2401',
              quota_bytes: 100000000000,
              cycle: 'monthly',
            },
            null,
            2,
          )
        }}</pre>
      </details>
    </section>
    <div class="panel records">
      <div class="row filters">
        <div class="segmented">
          <button v-if="admin" :aria-pressed="tab === 'keys'" @click="tab = 'keys'">API 密钥</button>
          <button :aria-pressed="tab === 'events' || !admin" @click="tab = 'events'">最近事件</button>
        </div>
      </div>
      <div v-if="tab === 'keys' && admin">
        <div v-for="k in data.keys" :key="k.id" class="row item">
          <KeyRound :size="18" />
          <div>
            <b>{{ k.name }}</b><small
              >{{ k.scope === 'read' ? '只读' : '业务操作' }} · {{ date(k.created_at) }}</small
            >
          </div>
          <button class="btn red" @click="open('event', k.id, 'revoke')">吊销</button>
        </div>
        <div v-if="!data.keys?.length" class="empty"><KeyRound />暂无 API 密钥，可为接入系统单独创建。</div>
      </div>
      <template v-else>
        <div v-for="e in slice(data.events)" :key="e.id" class="row item">
          <div>
            <b>{{ describe(e) }} · #{{ e.resource_id }}</b
            ><small>{{ relative(e.at) }} · {{ e.actor }} · {{ e.kind }}</small>
          </div>
          <Status :value="e.delivery">{{ labels[e.delivery] }}</Status>
          <button
            v-if="admin && h.webhook"
            class="icon"
            aria-label="重新投递此事件"
            @click="open('event', e.id, 'retry')"
          >
            <RefreshCw :size="16" />
          </button>
        </div>
        <p v-if="!count" class="empty">暂无操作记录</p>
      </template>
    </div>
  </template>
  <section v-else class="panel records">
    <div class="row filters">
      <label class="field-search"
        ><Search :size="17" /><input
          type="search"
          v-model="query"
          aria-label="筛选记录"
          :placeholder="page === 'subscriptions' ? '搜索订阅、用户或账号' : '搜索当前列表'"
      /></label>
      <select v-if="page === 'subscriptions'" v-model="filter" aria-label="订阅状态">
        <option value="">未释放订阅</option>
        <option value="soon">7 天内到期</option>
        <option
          v-for="(v, k) in states"
          v-show="!['available', 'offline', 'full', 'disabled'].includes(k)"
          :key="k"
          :value="k"
        >
          {{ v }}
        </option>
      </select>
      <select v-if="page === 'egresses'" v-model="filter" aria-label="资源池">
        <option value="">全部资源池</option>
        <option v-for="v in pools" :key="v">{{ v }}</option>
      </select>
      <button v-if="page === 'traffic'" class="btn" @click="download"><Download :size="16" />导出用量</button>
      <span class="caption">共 {{ count }} 条</span>
    </div>
    <div v-if="count" class="table-wrap" tabindex="0" role="region" :aria-label="pagesLabel(page)">
      <table v-if="page === 'subscriptions'" aria-label="订阅列表">
        <thead>
          <tr>
            <th scope="col">订阅</th>
            <th scope="col">用户</th>
            <th scope="col">出口</th>
            <th scope="col">本期用量 / 限额</th>
            <th scope="col">到期日 · UTC</th>
            <th scope="col">状态</th>
            <th scope="col">管理</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="s in slice(subs)" :key="s.id" @click="details(s)">
            <th scope="row">
              <button class="strong" @click.stop="details(s)">{{ s.name }}</button>
            </th>
            <td data-label="用户">{{ s.user }}</td>
            <td data-label="出口">{{ s.egress }}</td>
            <td data-label="本期用量 / 限额">
              {{ bytes(s.used_bytes) }} / {{ s.limit_bytes ? bytes(s.limit_bytes) : '不限'
              }}<progress
                v-if="s.limit_bytes"
                :value="s.used_bytes"
                :max="s.limit_bytes"
                aria-label="用量"
              ></progress>
            </td>
            <td data-label="到期日 · UTC">{{ date(s.expires_at) }}</td>
            <td data-label="状态"><Status :value="s.state" /></td>
            <td data-label="管理">
              <button class="plain" @click.stop="details(s)">详情<ChevronRight :size="15" /></button>
            </td>
          </tr>
        </tbody>
      </table>
      <table v-else-if="page === 'egresses'" aria-label="出口列表">
        <thead>
          <tr>
            <th scope="col">出口</th>
            <th scope="col">本地地址</th>
            <th scope="col">分配</th>
            <th scope="col">资源池</th>
            <th scope="col">本期用量</th>
            <th scope="col">状态</th>
            <th scope="col">管理</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="e in slice(exits)" :key="e.id">
            <th scope="row">
              {{ e.name }}<small>{{ e.public_ip || '未填写公网 IP' }}</small>
            </th>
            <td data-label="本地地址">
              {{ e.local_ip }}<small>{{ e.interface }}</small>
            </td>
            <td data-label="分配">
              {{ e.capacity === 1 ? '独享' : '共享' }} · {{ e.occupied }} / {{ e.capacity }}
            </td>
            <td data-label="资源池">{{ e.pool || '—' }}</td>
            <td data-label="本期用量">{{ bytes(e.used_bytes) }}</td>
            <td data-label="状态"><Status :value="e.state" /></td>
            <td data-label="管理">
              <div class="row" v-if="admin">
                <button class="plain" @click="open('egresses', e.id)">编辑</button
                ><button
                  class="icon"
                  :aria-label="e.enabled ? '停用出口' : '启用出口'"
                  @click="e.enabled ? open('event', e.id, 'disableExit') : toggle('egresses', e)"
                >
                  <component :is="e.enabled ? CirclePause : CirclePlay" :size="18" />
                </button>
              </div>
              <span v-else>只读</span>
            </td>
          </tr>
        </tbody>
      </table>
      <table v-else-if="page === 'users'" aria-label="用户列表">
        <thead>
          <tr>
            <th scope="col">用户</th>
            <th scope="col">外部 ID</th>
            <th scope="col">订阅数</th>
            <th scope="col">在用订阅用量</th>
            <th scope="col">创建日期</th>
            <th scope="col">状态</th>
            <th scope="col">管理</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="u in slice(users)" :key="u.id">
            <th scope="row">{{ u.name }}</th>
            <td data-label="外部 ID">{{ u.external_id || '—' }}</td>
            <td data-label="订阅数">
              <button class="plain" @click="go('subscriptions', u.name)">
                {{ owned(u.id).length }} 份<ChevronRight :size="15" />
              </button>
            </td>
            <td data-label="在用订阅用量">{{ bytes(owned(u.id).reduce((n, s) => n + s.used_bytes, 0)) }}</td>
            <td data-label="创建日期">{{ date(u.created_at) }}</td>
            <td data-label="状态"><Status :value="u.enabled ? 'active' : 'disabled'" /></td>
            <td data-label="管理">
              <div class="row" v-if="canEdit">
                <button class="plain" @click="open('users', u.id)">编辑</button
                ><button
                  class="icon"
                  :aria-label="u.enabled ? '停用用户' : '启用用户'"
                  @click="u.enabled ? open('event', u.id, 'disableUser') : toggle('users', u)"
                >
                  <component :is="u.enabled ? CirclePause : CirclePlay" :size="18" />
                </button>
              </div>
              <span v-else>只读</span>
            </td>
          </tr>
        </tbody>
      </table>
      <table v-else-if="page === 'connections'" aria-label="在线连接">
        <thead>
          <tr>
            <th scope="col">账号</th>
            <th scope="col">来源</th>
            <th scope="col">协议</th>
            <th scope="col">上传</th>
            <th scope="col">下载</th>
            <th scope="col">连接时间 · UTC</th>
            <th scope="col">管理</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in slice(conns)" :key="c.id">
            <th scope="row">{{ c.username }}</th>
            <td data-label="来源">{{ c.peer }}</td>
            <td data-label="协议">{{ c.protocol }}</td>
            <td data-label="上传">{{ bytes(c.up) }}</td>
            <td data-label="下载">{{ bytes(c.down) }}</td>
            <td data-label="连接时间 · UTC">{{ date(c.since, true) }}</td>
            <td data-label="管理">
              <button v-if="admin" class="plain red" @click="open('event', c.id, 'disconnect')">断开</button>
            </td>
          </tr>
        </tbody>
      </table>
      <table v-else aria-label="各账号累计用量">
        <thead>
          <tr>
            <th scope="col">账号</th>
            <th scope="col">系统模板</th>
            <th scope="col">订阅</th>
            <th scope="col">上传</th>
            <th scope="col">下载</th>
            <th scope="col">累计用量</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="a in slice(accountTraffic)" :key="a.id">
            <th scope="row">{{ a.username }}</th>
            <td data-label="系统模板">{{ profileNames[a.profile] }}</td>
            <td data-label="订阅">
              <button class="plain" @click="open('detail', a.subscription_id)">
                {{ subName(a.subscription_id) }}
              </button>
            </td>
            <td data-label="上传">{{ bytes(a.up) }}</td>
            <td data-label="下载">{{ bytes(a.down) }}</td>
            <td data-label="累计用量">{{ bytes(a.up + a.down) }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <div v-else class="empty">
      <Server />{{
        query || filter ? '没有匹配的记录' : page === 'connections' ? '当前没有在线连接' : '暂无记录'
      }}<button v-if="query || filter" class="plain" @click="go(page)">清除筛选</button>
    </div>
  </section>
  <div v-if="count > size && (page !== 'developer' || tab === 'events' || !admin)" class="row pager">
    <button class="icon" aria-label="上一页" :disabled="!current" @click="current--">
      <ChevronLeft :size="18" />
    </button>
    {{ current + 1 }} / {{ Math.ceil(count / size) }}
    <button class="icon" aria-label="下一页" :disabled="(current + 1) * size >= count" @click="current++">
      <ChevronRight :size="18" />
    </button>
  </div>
</template>
