<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue'
import { X, Copy, Eye, EyeOff, ChevronRight, Search, LogOut, Info, Check } from '@lucide/vue'
import {
  data,
  canEdit,
  admin,
  demo,
  dialog,
  api,
  logout,
  scope,
  refresh,
  open,
  go,
  notice,
  labels,
  date,
  bytes,
  profileNames,
  states,
  pools,
  type Sub,
  type Exit,
  type Person,
  type Kind,
  type Task,
  type Acc,
} from './model'
import Status from './Status.vue'
const props = defineProps<{ task: Task; record?: number; payload?: string }>()
const root = ref<HTMLDialogElement>()
const busy = ref(false)
const dirty = ref(false)
const problem = ref('')
const confirm = ref<{ verb: string; message: string; act: () => void }>()
const success = ref('')
const sub = computed(() => data.value.subscriptions.find((s) => s.id === props.record))
const existing = !props.record
  ? undefined
  : props.task === 'egresses'
    ? data.value.egresses.find((e) => e.id === props.record)
    : props.task === 'users'
      ? data.value.users.find((u) => u.id === props.record)
      : sub.value
const isForm = ['users', 'egresses', 'subscriptions', 'keys'].includes(props.task)
const titles: Record<string, string> = {
  detail: '订阅详情',
  search: '搜索',
  import: '批量导入订单',
  secret: '保存 API 密钥',
  about: '访问身份',
  event: '确认操作',
}
const title = computed(
  () =>
    confirm.value?.verb ||
    titles[props.task] ||
    (existing ? '编辑' : props.task === 'egresses' ? '添加' : '创建') + labels[props.task],
)
const search = ref('')
const results = computed(() => {
  const q = search.value.trim().toLowerCase()
  return [
    ...data.value.subscriptions.map((s) => ({
      name: s.name,
      type: '订阅',
      info: s.user + ' · ' + s.egress,
      act: () => open('detail', s.id),
    })),
    ...data.value.egresses.map((e) => ({
      name: e.name,
      type: '出口',
      info: e.public_ip || e.local_ip,
      act: () => go('egresses', e.name),
    })),
    ...data.value.users.map((u) => ({
      name: u.name,
      type: '用户',
      info: u.external_id || '',
      act: () => go('users', u.name),
    })),
  ]
    .filter((r) => (r.name + r.info + r.type).toLowerCase().includes(q))
    .slice(0, 12)
})
const available = computed(() => data.value.egresses.filter((e) => e.state === 'available'))
const selected = existing as (Exit & Sub) | undefined
const allowUsers = computed(() => data.value.users.filter((u) => u.enabled))
const userMode = ref(allowUsers.value.length ? 'existing' : 'new')
const userName = ref('')
const mode = ref((selected?.capacity ?? 1) === 1 ? 'exclusive' : 'shared')
const network = ref(
  selected ? selected.interface + ' ' + selected.local_ip : data.value.health.addresses[0]?.join(' ') || '',
)
const originalExpiry = selected?.expires_at ? date(selected.expires_at, true).replace(' ', 'T') : ''
const form = ref({
  name: existing?.name || '',
  external_id: existing?.external_id || '',
  note: existing?.note || '',
  user_id: selected?.user_id || allowUsers.value[0]?.id || 0,
  egress_id: selected?.egress_id || available.value[0]?.id || 0,
  pool: selected?.pool || '',
  interface: selected?.interface || 'eth0',
  local_ip: selected?.local_ip || '',
  public_ip: selected?.public_ip || '',
  capacity: selected?.capacity || 10,
  quota: (selected?.quota_bytes || 0) / 1e9 || '',
  cycle: selected?.cycle || 'monthly',
  down_mbps: selected?.down_mbps || '',
  up_mbps: selected?.up_mbps || '',
  max_connections: selected?.max_connections || '',
  expires_at: originalExpiry,
  allow_from: selected?.allow_from || '',
  allow_udp: selected?.allow_udp || false,
  scope: 'read',
})
const target = computed(() => data.value.egresses.find((e) => e.id === form.value.egress_id))
const accounts = computed(() => data.value.accounts.filter((a) => a.subscription_id === props.record))
const secrets = ref<Acc[]>([])
const importBody = ref('')
const subAction = ref('')
const extra = ref<number>(30)
const destination = ref(available.value.find((e) => e.id !== sub.value?.egress_id)?.id || 0)
const isAlert = computed(() => props.task === 'event' || !!confirm.value)
const isSmall = computed(() => isAlert.value || ['about', 'search', 'secret'].includes(props.task))
const apiError = (e: unknown) => {
  problem.value = (e as Error).message
}
function close() {
  if (busy.value) return
  if (confirm.value) {
    if (props.task === 'event') dialog.value = undefined
    else confirm.value = undefined
    return
  }
  if (dirty.value) {
    ask('放弃更改', '关闭后，当前未保存的输入会丢失。', () => (dialog.value = undefined))
    return
  }
  dialog.value = undefined
}
function ask(verb: string, message: string, act: () => void) {
  confirm.value = { verb, message, act }
  nextTick(() => root.value?.querySelector<HTMLButtonElement>('.keep')?.focus())
}
const events: Record<string, [string, string, string, string, unknown]> = {
  revoke: ['吊销密钥', '所有使用该密钥的接入系统都将失去访问权限。', 'keys/' + props.record, 'DELETE', null],
  retry: [
    '重新投递',
    '将重新发送相同事件，请确认接收方会按事件 ID 去重。',
    'events/' + props.record + '/retry',
    'POST',
    {},
  ],
  disconnect: ['断开连接', '此连接会立即关闭。订阅仍然有效。', 'connections/' + props.record, 'DELETE', null],
  disableExit: [
    '停用出口',
    '所有关联订阅将暂停转发，已有连接立即断开。',
    'egresses/' + props.record,
    'PATCH',
    { enabled: false },
  ],
  disableUser: [
    '停用用户',
    '该用户的全部订阅将暂停转发，已有连接立即断开。',
    'users/' + props.record,
    'PATCH',
    { enabled: false },
  ],
}
function cancelNav(e: BeforeUnloadEvent) {
  if (dirty.value) {
    e.preventDefault()
    e.returnValue = true
  }
}
onMounted(() => {
  const el = root.value!
  el.showModal()
  if (props.task === 'event' && props.payload) {
    const [title, msg, url, method, body] = events[props.payload]
    ask(title, msg, () => send(url, method, body || undefined))
  }
  window.addEventListener('beforeunload', cancelNav)
})
onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', cancelNav)
  root.value?.close()
})
let last = '',
  key = ''
async function send(path: string, method = 'POST', body: unknown = {}, stay = false) {
  if (busy.value) return
  busy.value = true
  problem.value = ''
  success.value = ''
  try {
    const signature = JSON.stringify([path, method, body])
    if (last !== signature) {
      key = crypto.randomUUID()
      last = signature
    }
    const response = await api(path, method, body, key)
    dirty.value = false
    confirm.value = undefined
    last = ''
    await refresh()
    if (!dialog.value) return
    if (path === 'keys' && response.result?.token) {
      open('secret', undefined, response.result.token)
      return
    }
    if (path === 'subscriptions') {
      if (response.accounts?.length) {
        open('detail', response.id, 'created')
        return
      }
    }
    if (stay && props.task === 'detail') {
      subAction.value = ''
      secrets.value = []
      success.value = '已更新订阅'
      return
    }
    if (props.task === 'subscriptions' && props.record && method === 'PATCH') {
      open('detail', props.record)
      return
    }
    dialog.value = undefined
    notice(path === 'import' ? '导入成功，已更新订阅列表' : '操作已保存')
  } catch (e) {
    apiError(e)
  } finally {
    busy.value = false
  }
}
function save() {
  const f = form.value
  const kind = props.task as Kind
  if (kind === 'keys') {
    send('keys', 'POST', { name: f.name, scope: f.scope })
    return
  }
  const b: Record<string, unknown> = { name: f.name.trim(), note: f.note, external_id: f.external_id || null }
  if (existing) b.version = existing.version
  if (kind !== 'users')
    Object.assign(b, {
      quota_bytes: Math.round(Number(f.quota) * 1e9),
      cycle: f.cycle,
      up_mbps: Number(f.up_mbps),
      down_mbps: Number(f.down_mbps),
      max_connections: Number(f.max_connections),
    })
  if (kind === 'egresses') {
    const [nic, ip] = demo.value ? [f.interface, f.local_ip] : network.value.split(' ')
    Object.assign(b, {
      local_ip: ip,
      interface: nic,
      public_ip: f.public_ip || null,
      pool: f.pool,
      capacity: mode.value === 'exclusive' ? 1 : Number(f.capacity),
    })
    if (existing) {
      for (const k of ['interface', 'local_ip', 'public_ip'] as const) if (selected?.[k] === b[k]) delete b[k]
    }
  }
  if (kind === 'subscriptions') {
    if (!existing) {
      if (userMode.value === 'new') b.user = { name: userName.value }
      else b.user_id = f.user_id
      b.egress_id = f.egress_id
      if (!b.name) delete b.name
    }
    Object.assign(b, {
      allow_from: f.allow_from,
      allow_udp: f.allow_udp,
      expires_at:
        f.expires_at === originalExpiry
          ? selected?.expires_at || 0
          : f.expires_at
            ? Math.floor(Date.parse(f.expires_at + 'Z') / 1000)
            : 0,
    })
  }
  const path = existing ? kind + '/' + props.record : kind
  if (existing)
    for (const k of Object.keys(b)) if (k !== 'version' && b[k] === existing[k as keyof Person]) delete b[k]
  if (existing && Object.keys(b).length === 1) {
    dirty.value = false
    close()
    return
  }
  const commit = () => send(path, existing ? 'PATCH' : 'POST', b)
  if (
    existing &&
    Object.keys(b).some((k) =>
      [
        'quota_bytes',
        'cycle',
        'allow_udp',
        'allow_from',
        'expires_at',
        'max_connections',
        'up_mbps',
        'down_mbps',
      ].includes(k),
    )
  )
    ask('保存并断开连接', '策略变更将断开受影响的连接，客户端需要重新连接。', commit)
  else commit()
}
async function reveal() {
  if (secrets.value.length) {
    secrets.value = []
    return
  }
  try {
    secrets.value = (await api('subscriptions/' + props.record + '/credentials')).accounts
  } catch (e) {
    apiError(e)
  }
}
async function copy(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    success.value = '已复制到剪贴板'
  } catch {
    problem.value = '浏览器不允许访问剪贴板，请选择文本复制。'
  }
}
function url(a: Acc) {
  const endpoint = data.value.health.advertised || data.value.health.listen[0]
  return (
    'socks5://' + encodeURIComponent(a.username) + ':' + encodeURIComponent(a.password || '') + '@' + endpoint
  )
}
const subPath = 'subscriptions/' + props.record + '/'
function subChange(verb: string, action: string, msg: string) {
  ask(verb, msg, () => send(subPath + action, 'POST', { version: sub.value?.version }, true))
}
function adjust(kind: string, n: number) {
  subAction.value = kind
  extra.value = n
}
function extraSubmit() {
  const what = subAction.value
  const params =
    what === 'renew'
      ? { days: Number(extra.value) }
      : what === 'topup'
        ? { bytes: Math.round(Number(extra.value) * 1e9) }
        : { egress_id: destination.value }
  const commit = () => send(subPath + what, 'POST', { ...params, version: sub.value?.version }, true)
  if (what === 'transfer') ask('更换出口', '已有连接将断开，账号、到期日和已用额度保持不变。', commit)
  else commit()
}
function accAction(a: Acc, verb: string) {
  const run = () => send('accounts/' + a.id + '/' + verb, 'POST', {}, true)
  if (verb === 'enable') run()
  else
    ask(
      verb === 'rotate' ? '重置密码' : '停用账号',
      profileNames[a.profile] + ' 的现有连接会断开，其他三个账号不受影响。',
      run,
    )
}
const preview = ref<{ name: string; egress_id: number; egress: string; user: string; carry_bytes: number }[]>(
  [],
)
async function submitImport() {
  try {
    const b = JSON.parse(importBody.value)
    if (!Array.isArray(b.orders) || !b.orders.length) throw Error('需要包含 orders 数组的 JSON 对象')
    if (!preview.value.length) {
      busy.value = true
      problem.value = ''
      try {
        preview.value = (await api('import/preview', 'POST', b)).orders
      } finally {
        busy.value = false
      }
      return
    }
    // Preserve the exact assignments reviewed by the operator. If capacity
    // changed, the atomic import fails rather than picking a different exit.
    for (const [i, o] of b.orders.entries()) {
      delete o.pool
      o.egress_id = preview.value[i].egress_id
    }
    await send('import', 'POST', b)
  } catch (e) {
    apiError(e)
  }
}
function resetPreview() {
  dirty.value = true
  preview.value = []
  problem.value = ''
}
</script>
<template>
  <dialog
    ref="root"
    aria-labelledby="task-title"
    :class="['sheet', { compact: isSmall, alert: isAlert }]"
    @cancel.prevent="close"
    @click.self="close"
  >
    <div class="sheet-content" :inert="busy" :aria-busy="busy">
      <header class="heading row">
        <h2 id="task-title">{{ title }}</h2>
        <button class="icon" aria-label="关闭" @click="close"><X :size="19" /></button>
      </header>
      <template v-if="confirm">
        <section class="sheet-body">
          <p>{{ confirm.message }}</p>
        </section>
        <footer class="row">
          <button class="btn keep" @click="close">
            {{ confirm.verb === '放弃更改' ? '继续编辑' : '取消' }}</button><button
            class="destructive"
            :disabled="busy"
            @click="confirm.act"
          >
            {{ confirm.verb }}
          </button>
        </footer>
      </template>
      <template v-else-if="task === 'search'">
        <div class="sheet-body">
          <label class="field-search"
            ><Search :size="18" /><input
              type="search"
              v-model="search"
              @keydown.esc.prevent="close"
              autofocus
              aria-label="全局搜索"
              placeholder="搜索用户、订阅或出口"
          /></label>
          <button v-for="(r, i) in results" :key="i" class="row result" @click="r.act">
            <small>{{ r.type }}</small><b>{{ r.name }}</b
            ><span>{{ r.info }}</span
            ><ChevronRight :size="16" />
          </button>
          <p v-if="!results.length" class="empty">没有匹配的记录</p>
        </div>
      </template>
      <template v-else-if="task === 'about'">
        <div class="sheet-body">
          <p>{{ scope }} · {{ demo ? '本机演示' : '管理令牌登录' }}</p>
          <p v-if="demo">此模式使用内存样本，未开启 SOCKS5 监听。重启演示后恢复初始数据。</p>
          <button v-else class="btn" @click="logout"><LogOut :size="16" />退出登录</button>
        </div>
      </template>
      <template v-else-if="task === 'secret'">
        <section class="sheet-body">
          <p>密钥只展示一次，请保存到接入系统的密钥管理器。</p>
          <code class="secret">{{ payload }}</code><button class="btn" @click="copy(payload!)">
            <Copy :size="16" />复制密钥
          </button>
        </section>
        <footer class="row"><button class="primary" @click="close">已保存</button></footer>
      </template>
      <template v-else-if="task === 'import'">
        <section class="sheet-body">
          <p>每批最多 200 份。用户和订阅可一同创建。已有出口用 egress_id 关联。</p>
          <label
            >订单 JSON<textarea
              rows="14"
              v-model="importBody"
              @input="resetPreview"
              :placeholder="
                JSON.stringify(
                  { orders: [{ user: { name: '林青' }, egress_id: 1, external_id: 'O-2401' }] },
                  null,
                  2,
                )
              "
            ></textarea>
          </label>
          <div v-if="preview.length">
            <p>预检通过。确认以下分配后再写入，每份订阅生成四个账号。</p>
            <div v-for="(o, i) in preview" :key="i" class="item">
              <b>{{ i + 1 }}. {{ o.name }}</b
              ><small>{{ o.user }} · {{ o.egress }} · 迁入用量 {{ bytes(o.carry_bytes) }}</small>
            </div>
          </div>
        </section>
        <footer class="row">
          <button class="btn" @click="close">取消</button>
          <button class="primary" @click="submitImport">
            {{ preview.length ? '导入 ' + preview.length + ' 份订阅' : '预检分配' }}
          </button>
        </footer>
      </template>
      <template v-else-if="task === 'detail' && sub">
        <section class="sheet-body">
          <p v-if="payload === 'created' && !success" class="hint good">
            <Check :size="16" />订阅已创建，四个账号共用这份额度。
          </p>
          <div class="row heading">
            <h2>{{ sub.name }}</h2>
            <Status :value="sub.state" />
          </div>
          <dl>
            <dt>用户</dt>
            <dd>{{ sub.user }}</dd>
            <dt>出口</dt>
            <dd>{{ sub.egress }}</dd>
            <dt>用量 / 额度</dt>
            <dd>{{ bytes(sub.used_bytes) }} / {{ sub.limit_bytes ? bytes(sub.limit_bytes) : '不限' }}</dd>
            <template v-if="sub.carried_bytes"
              ><dt>其中迁入</dt>
              <dd>{{ bytes(sub.carried_bytes) }}</dd></template
            >
            <dt>到期时间</dt>
            <dd>{{ sub.expires_at ? date(sub.expires_at, true) + ' UTC' : '永久' }}</dd>
            <dt>上行 / 下行</dt>
            <dd>{{ sub.up_mbps || '不限' }} / {{ sub.down_mbps || '不限' }} Mbps</dd>
            <dt>外部 ID</dt>
            <dd>{{ sub.external_id || '—' }}</dd>
          </dl>
          <template v-if="!sub.released_at && canEdit">
            <div class="row wrap operations">
              <button class="btn" @click="open('subscriptions', sub.id)">编辑</button>
              <button v-if="sub.expires_at" class="btn" @click="adjust('renew', 30)">续期</button>
              <button v-if="sub.quota_bytes" class="btn" @click="adjust('topup', 10)">加量</button>
              <button class="btn" @click="subAction = 'transfer'">换出口</button>
              <button
                class="btn"
                @click="
                  sub.enabled
                    ? subChange('暂停订阅', 'suspend', '这份订阅的四个账号将停止转发，出口仍保留。')
                    : send(subPath + 'resume', 'POST', { version: sub.version }, true)
                "
              >
                {{ sub.enabled ? '暂停' : '恢复' }}
              </button>
            </div>
            <form v-if="subAction" class="inlineform" @submit.prevent="extraSubmit">
              <label v-if="subAction === 'transfer'"
                >新出口<select required v-model="destination">
                  <option :value="0" disabled>选择其他可用出口</option>
                  <option
                    v-for="e in available.filter((e) => e.id !== sub?.egress_id)"
                    :key="e.id"
                    :value="e.id"
                  >
                    {{ e.name }}
                  </option>
                </select></label
              >
              <label v-else
                >{{ subAction === 'renew' ? '续期天数' : '当期增加流量 (GB)'
                }}<input
                  type="number"
                  v-model="extra"
                  required
                  :min="subAction === 'renew' ? 1 : 0.001"
                  :step="subAction === 'renew' ? 1 : 0.001"
              /></label>
              <p class="hint">更改后，此订阅的现有连接需要重连。</p>
              <div class="row">
                <button type="button" class="btn" @click="subAction = ''">取消</button
                ><button class="primary" :disabled="busy || (subAction === 'transfer' && !destination)">
                  确认{{ subAction === 'renew' ? '续期' : subAction === 'transfer' ? '更换' : '加量' }}
                </button>
              </div>
            </form>
          </template>
          <div class="heading row">
            <h3>SOCKS5 账号</h3>
            <button v-if="canEdit && !sub.released_at" class="plain" @click="reveal">
              <component :is="secrets.length ? EyeOff : Eye" :size="16" />{{
                secrets.length ? '隐藏密码' : '查看凭据'
              }}
            </button>
          </div>
          <p class="hint">
            {{ demo ? '演示凭据不提供网络连接。' : data.health.advertised || data.health.listen.join(' · ') }}
          </p>
          <section class="account" v-for="(a, i) in accounts" :key="a.id">
            <div class="row">
              <i class="dot" :class="'slice' + i"></i><b>{{ profileNames[a.profile] }}</b
              ><span>{{ bytes(a.up + a.down) }}</span
              ><small v-if="!a.enabled">已停用</small>
            </div>
            <code>{{ a.username }}</code>
            <template v-if="secrets[i]"
              ><code>{{ secrets[i].password }}</code>
              <button class="plain" @click="copy(url(secrets[i]))"><Copy :size="14" />复制连接</button>
            </template>
            <div v-if="canEdit && !sub.released_at" class="row">
              <button class="plain" @click="accAction(a, 'rotate')">重置密码</button
              ><button class="plain" @click="accAction(a, a.enabled ? 'disable' : 'enable')">
                {{ a.enabled ? '停用' : '启用' }}
              </button>
            </div>
          </section>
          <div v-if="canEdit && !sub.released_at" class="row wrap">
            <button v-if="secrets.length" class="btn" @click="copy(secrets.map(url).join('\n'))">
              <Copy :size="15" />复制全部连接
            </button>
            <button
              class="btn"
              @click="subChange('重置全部密码', 'rotate', '四个账号的旧密码将立即失效，已有连接将断开。')"
            >
              重置全部密码
            </button>
            <button
              class="plain red"
              @click="
                subChange(
                  '释放订阅',
                  'release',
                  '此操作不可撤销。四个账号将永久停用，出口可重新分配，历史统计保留。',
                )
              "
            >
              释放订阅
            </button>
          </div>
        </section>
      </template>
      <template v-else-if="isForm">
        <form
          class="sheet-body edit"
          id="edit-form"
          @submit.prevent="save"
          @input="dirty = true"
          @change="dirty = true"
        >
          <template v-if="task === 'subscriptions'">
            <template v-if="!existing">
              <div class="segmented" role="group" aria-label="用户选择">
                <button
                  type="button"
                  :aria-pressed="userMode === 'existing'"
                  :disabled="!allowUsers.length"
                  @click="userMode = 'existing'"
                >
                  已有用户
                </button>
                <button type="button" :aria-pressed="userMode === 'new'" @click="userMode = 'new'">
                  新建用户
                </button>
              </div>
              <label v-if="userMode === 'existing'"
                >所属用户<select v-model="form.user_id" required>
                  <option v-for="u in allowUsers" :key="u.id" :value="u.id">
                    {{ u.name }} · #{{ u.id }}
                  </option>
                </select></label
              >
              <label v-else
                >用户名称<input v-model="userName" maxlength="48" required placeholder="例如，林青"
              /></label>
              <label
                >分配出口<select v-model="form.egress_id" required>
                  <option disabled :value="0">暂无可分配出口</option>
                  <option v-for="e in available" :key="e.id" :value="e.id">
                    {{ e.name }} · {{ e.capacity === 1 ? '独享' : '共享' }} · 余 {{ e.capacity - e.occupied }}
                  </option>
                </select></label
              >
              <p v-if="!available.length" class="hint">请先在出口管理中添加或释放出口。</p>
              <p v-if="target" class="hint">
                {{ target.interface }} · {{ target.public_ip || target.local_ip }}
              </p>
            </template>
            <p v-else class="hint">{{ sub?.user }} · {{ sub?.egress }}。如需更换出口，可返回订阅详情。</p>
          </template>
          <label
            >{{ labels[task] }}名称<input
              type="text"
              v-model="form.name"
              maxlength="52"
              :required="task !== 'subscriptions' || !!existing"
              :placeholder="task === 'subscriptions' ? '留空按用户和出口命名' : '输入名称'"
          /></label>
          <label v-if="task === 'keys'"
            >访问权限<select v-model="form.scope">
              <option value="read">只读 · 不含凭据</option>
              <option value="operator">业务操作 · 含用户、订阅和凭据</option>
            </select></label
          >
          <template v-if="task === 'egresses'">
            <div class="fields" v-if="demo">
              <label>网络接口<input v-model="form.interface" required /></label
              ><label>本地 IP<input v-model="form.local_ip" placeholder="192.0.2.80" required /></label>
            </div>
            <label v-else
              >源接口与地址<select v-model="network" required :disabled="!!selected?.occupied">
                <option disabled value="">请选择本机地址</option>
                <option v-for="pair in data.health.addresses" :key="pair.join(' ')" :value="pair.join(' ')">
                  {{ pair[0] }} · {{ pair[1] }}
                </option>
              </select></label
            >
            <label
              >公网 IP（选填）<input
                v-model="form.public_ip"
                :disabled="!!selected?.occupied"
                placeholder="仅作标识，不会修改网络配置"
            /></label>
            <label
              >资源池（选填）<input
                list="pools"
                v-model="form.pool"
                placeholder="输入新名称或选择现有资源池"
              /><datalist id="pools">
                <option v-for="p in pools" :key="p">{{ p }}</option>
              </datalist></label
            >
            <div class="fields">
              <label
                >分配模式<select v-model="mode" @change="form.capacity = Math.max(2, form.capacity)">
                  <option value="exclusive">独享</option>
                  <option value="shared">共享</option>
                </select></label
              >
              <label v-if="mode === 'shared'"
                >最多订阅数<input type="number" v-model="form.capacity" min="2" max="1000000" required
              /></label>
            </div>
            <p class="hint">
              {{
                mode === 'exclusive'
                  ? '仅允许一份订阅占用，释放后才能再次分配。'
                  : '共享出口地址，每份订阅有独立的四个账号。'
              }}
            </p>
          </template>
          <template v-if="task === 'subscriptions' || task === 'egresses'">
            <label v-if="task === 'subscriptions'"
              >到期时间（UTC，留空为永久）<input type="datetime-local" v-model="form.expires_at"
            /></label>
            <div class="fields">
              <label
                >流量额度 (GB)<input
                  type="number"
                  min="0"
                  max="9000000"
                  step="any"
                  placeholder="不限"
                  v-model="form.quota"
              /></label>
              <label
                >重置周期<select v-model="form.cycle">
                  <option value="monthly">每月 1 日</option>
                  <option value="daily">每日</option>
                  <option value="never">不重置</option>
                </select></label
              >
            </div>
            <p class="hint">
              <Info :size="16" />{{
                task === 'subscriptions'
                  ? '四个系统账号共用额度，上传与下载合计。'
                  : '此限制对出口下所有订阅合计生效。'
              }}
            </p>
            <details
              :open="
                !!(
                  form.max_connections ||
                  form.up_mbps ||
                  form.down_mbps ||
                  form.allow_udp ||
                  form.allow_from
                )
              "
            >
              <summary>限速、并发与访问策略</summary>
              <div class="fields">
                <label
                  >上行 (Mbps)<input
                    type="number"
                    min="0"
                    max="1000000"
                    v-model="form.up_mbps"
                    placeholder="不限"
                /></label>
                <label
                  >下行 (Mbps)<input
                    type="number"
                    min="0"
                    max="1000000"
                    v-model="form.down_mbps"
                    placeholder="不限"
                /></label>
              </div>
              <label
                >最大并发连接<input
                  type="number"
                  min="0"
                  max="1000000"
                  v-model="form.max_connections"
                  placeholder="不限"
              /></label>
              <template v-if="task === 'subscriptions'">
                <label
                  >来源白名单（CIDR，逗号分隔）<input v-model="form.allow_from" placeholder="留空不限制来源"
                /></label>
                <label class="check"><input type="checkbox" v-model="form.allow_udp" />允许 UDP 转发</label>
              </template>
            </details>
          </template>
          <template v-if="task !== 'keys'">
            <label
              >外部 ID（选填）<input
                v-model="form.external_id"
                placeholder="关联已有业务系统"
                maxlength="120"
            /></label>
            <label>备注（选填）<textarea v-model="form.note" rows="2" maxlength="300"></textarea></label>
          </template>
        </form>
        <footer class="row">
          <button
            v-if="existing && task !== 'subscriptions'"
            class="plain red"
            @click="
              ask('删除' + labels[task], '仅可删除从未关联订阅的记录。此操作不可撤销。', () =>
                send(task + '/' + record, 'DELETE'),
              )
            "
          >
            删除
          </button>
          <span class="spacer"></span><button class="btn" @click="close">取消</button>
          <button
            class="primary"
            form="edit-form"
            type="submit"
            :disabled="busy || (task === 'subscriptions' && !existing && !form.egress_id)"
          >
            {{ busy ? '保存中…' : existing ? '保存更改' : title }}
          </button>
        </footer>
      </template>
      <div v-if="problem" role="alert" class="error">{{ problem }}</div>
      <div v-else-if="success" role="status" class="saved">{{ success }}</div>
    </div>
  </dialog>
</template>
