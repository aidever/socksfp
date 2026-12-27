import { computed, ref, shallowRef } from 'vue'
import {
  LayoutDashboard,
  Network,
  Users,
  Ticket,
  Activity,
  ChartNoAxesCombined,
  CodeXml,
  Settings2,
} from '@lucide/vue'

export const pages = {
  overview: ['运行概览', LayoutDashboard],
  egresses: ['出口管理', Network],
  users: ['用户管理', Users],
  subscriptions: ['订阅管理', Ticket],
  connections: ['在线连接', Activity],
  traffic: ['流量统计', ChartNoAxesCombined],
  developer: ['商家接入', CodeXml],
  settings: ['系统设置', Settings2],
} as const
export type Page = keyof typeof pages
export type Kind = 'egresses' | 'users' | 'subscriptions' | 'keys'
export type Task = Kind | 'detail' | 'search' | 'import' | 'secret' | 'event' | 'address' | 'about'
export type Person = {
  id: number
  name: string
  note: string
  enabled: boolean
  version: number
  external_id: string | null
  created_at: number
}
export type Limit = {
  state: string
  cycle: string
  up_mbps: number
  down_mbps: number
  up: number
  down: number
  used_bytes: number
  limit_bytes: number
  credit_bytes: number
  quota_bytes: number
  max_connections: number
}
export type Exit = Person &
  Limit & {
    pool: string
    local_ip: string
    public_ip: string | null
    interface: string
    capacity: number
    occupied: number
  }
export type Sub = Person &
  Limit & {
    user: string
    egress: string
    user_id: number
    egress_id: number
    expires_at: number
    allow_udp: boolean
    allow_from: string
    carried_bytes: number
    released_at: number | null
  }
export type Acc = {
  id: number
  username: string
  profile: string
  password?: string
  enabled: boolean
  up: number
  down: number
  subscription_id: number
}
export type Conn = {
  id: number
  username: string
  protocol: string
  since: number
  peer: string
  subscription_id: number
  egress_id: number
  account_id: number
  profile: string
  up: number
  down: number
  user_id: number
}
export type Log = {
  id: number
  at: number
  actor: string
  kind: string
  delivery: string
  attempts: number
  resource_id: number
  data: Record<string, unknown>
}
export type Point = { hour: number; up: number; down: number }
type Health = {
  time: number
  version: string
  demo: boolean
  webhook: boolean
  meter_ok: boolean
  addresses: [string, string][]
  listen: string[]
  advertised: string
  profiles: string
  hooks: Record<string, Record<string, number>>
  tcp_rmem: number
  max_sessions: number
}
export type Snapshot = {
  health: Health
  scope: string
  subscriptions: Sub[]
  accounts: Acc[]
  users: Person[]
  egresses: Exit[]
  connections: Conn[]
  events: Log[]
  keys?: { id: number; scope: string; name: string; created_at: number }[]
  traffic: Point[]
}
export const profileNames: Record<string, string> = {
  windows: 'Windows',
  apple: 'iOS / macOS',
  android: 'Android',
  linux: 'Linux',
}
export const states: Record<string, string> = {
  active: '正常',
  available: '可分配',
  disabled: '已停用',
  offline: '离线',
  full: '已满',
  expired: '已到期',
  exhausted: '已耗尽',
  suspended: '已暂停',
  released: '已释放',
  user_disabled: '用户停用',
  egress_unavailable: '出口不可用',
}
export const labels: Record<string, string> = {
  users: '用户',
  egresses: '出口',
  subscriptions: '订阅',
  keys: 'API 密钥',
}
const topics: Record<string, string> = {
  subscription: '订阅',
  user: '用户',
  key: '密钥',
  account: '账号',
  egress: '出口',
  credentials: '凭据',
  quota: '额度',
  import: '导入',
  event: '事件',
  connection: '连接',
}
const verbs: Record<string, string> = {
  created: '已创建',
  rotated: '已重置密码',
  viewed: '已查看',
  updated: '已更新',
  suspended: '已暂停',
  resumed: '已恢复',
  transferred: '已更换出口',
  renewed: '已续期',
  topped_up: '已加量',
  deleted: '已删除',
  revoked: '已吊销',
  closed: '已断开',
  released: '已释放',
  completed: '已完成',
  disabled: '已停用',
  enabled: '已启用',
  warning: '已达 90%',
  exhausted: '已耗尽',
  expiring: '即将到期',
  expired: '已到期',
  reset: '已重置',
  online: '已恢复',
  offline: '已离线',
  retried: '已重新投递',
}
export function describe(e: Log) {
  const [topic, verb] = e.kind.split('.')
  return (topics[topic] || topic) + (verbs[verb] || verb)
}
export function bytes(v = 0) {
  const idx = v > 0 ? Math.min(5, Math.floor(Math.log10(v) / 3)) : 0
  return (
    (v / 1000 ** idx).toLocaleString('zh-CN', { maximumFractionDigits: 2 }) +
    ' ' +
    ['B', 'KB', 'MB', 'GB', 'TB', 'PB'][idx]
  )
}
export function date(t: number, time = false) {
  if (!t) return '永久'
  return new Date(t * 1000)
    .toISOString()
    .slice(0, time ? 16 : 10)
    .replace('T', ' ')
}
export function relative(t: number) {
  const seconds = Math.max(0, Math.floor(Date.now() / 1000) - t)
  return seconds < 60
    ? '刚刚'
    : seconds < 3600
      ? Math.floor(seconds / 60) + ' 分钟前'
      : seconds < 86400
        ? Math.floor(seconds / 3600) + ' 小时前'
        : date(t)
}
export const percent = (v: number, n: number) => (n ? Math.min(100, (v / n) * 100) : 0)
export const page = ref<Page>('overview')
export const filter = ref('')
export const query = ref('')
export const snap = shallowRef<Snapshot>()
export const data = computed(() => snap.value!)
export const canEdit = computed(() => snap.value?.scope !== 'read')
export const admin = computed(() => snap.value?.scope === 'admin')
export const demo = ref(false)
export const token = ref('')
export const error = ref('')
export const refreshing = ref(false)
export const toast = ref('')
export const dialog = ref<{ task: Task; id?: number; payload?: string }>()
let timer: number
export function notice(text: string) {
  toast.value = text
  clearTimeout(timer)
  timer = window.setTimeout(() => (toast.value = ''), 3100)
}
export function open(task: Task, id?: number, payload?: string) {
  dialog.value = { task, id, payload }
}
export function go(p: Page, q = '', state = '') {
  dialog.value = undefined
  page.value = p
  query.value = q
  filter.value = state
  if (location.hash !== '#' + p) location.hash = p
  document.title = pages[p][0] + ' · socksfp'
  window.scrollTo({ top: 0 })
}
export function route() {
  const p = location.hash.slice(1)
  if (Object.hasOwn(pages, p) && p !== page.value) go(p as Page)
  else if (!p) go('overview')
}
export async function api(path: string, method = 'GET', body?: unknown, key?: string) {
  const headers: Record<string, string> = { Authorization: 'Bearer ' + token.value }
  if (key) headers['Idempotency-Key'] = key
  if (body) headers['Content-Type'] = 'application/json'
  const controller = new AbortController()
  const timeout = setTimeout(() => controller.abort(), 15000)
  try {
    const res = await fetch('/api/v1/' + path, {
      method,
      headers,
      body: body ? JSON.stringify(body) : undefined,
      signal: controller.signal,
    })
    if (res.status === 401) {
      logout()
      throw Error('管理令牌无效或已被吊销')
    }
    const payload = await res.json().catch(() => null)
    if (!res.ok || !payload) throw Error(payload?.error || '请求失败 · HTTP ' + res.status)
    return payload
  } catch (e) {
    if (e instanceof TypeError || controller.signal.aborted) throw Error('节点未响应，请检查网络后重试')
    throw e
  } finally {
    clearTimeout(timeout)
  }
}
let requestNo = 0
export async function refresh() {
  const ticket = ++requestNo
  refreshing.value = true
  try {
    const snapshot = await api('snapshot')
    if (ticket !== requestNo) return
    snap.value = snapshot
    error.value = ''
    if (!demo.value) sessionStorage.setItem('socksfp-token', token.value)
  } catch (e) {
    if (ticket === requestNo || !snap.value) error.value = (e as Error).message
  } finally {
    if (ticket === requestNo || !snap.value) refreshing.value = false
  }
}
export function logout() {
  ++requestNo
  sessionStorage.removeItem('socksfp-token')
  snap.value = undefined
  token.value = ''
  dialog.value = undefined
  error.value = ''
}
export const subs = computed(() => data.value.subscriptions.filter((s) => s.state !== 'released'))
export const active = computed(() => subs.value.filter((s) => s.state === 'active'))
export const online = computed(() =>
  data.value.egresses.filter((e) => ['available', 'full'].includes(e.state)),
)
export const pools = computed(() => [...new Set(data.value.egresses.map((e) => e.pool).filter(Boolean))])
export function action() {
  if (page.value === 'users') return 'users'
  if (page.value === 'developer') return 'keys'
  if (page.value === 'egresses' || !data.value.egresses.length) return 'egresses'
  return 'subscriptions'
}
export const scope = computed(
  () => ({ admin: '管理员', operator: '业务操作员', read: '只读访问' })[data.value.scope],
)
export function statusClass(s: string) {
  if (['active', 'available', 'delivered', 'enabled'].includes(s)) return 'ok'
  if (['offline', 'exhausted', 'failed', 'egress_unavailable'].includes(s)) return 'bad'
  if (['expired', 'full', 'pending', 'suspended'].includes(s)) return 'warn'
  return ''
}
