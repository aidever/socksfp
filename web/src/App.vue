<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, computed, watch, nextTick } from 'vue'
import {
  PanelLeft,
  RefreshCw,
  Search,
  Plus,
  ChevronRight,
  Menu,
  Command,
  Server,
  ArrowRight,
  X,
  UserRound,
} from '@lucide/vue'
import {
  pages,
  page,
  go,
  action,
  labels,
  route,
  data,
  snap,
  refresh,
  refreshing,
  error,
  demo,
  token,
  dialog,
  open,
  toast,
  notice,
  admin,
  canEdit,
  scope,
  type Page,
} from './model'
import Mark from './Mark.vue'
import Overview from './Overview.vue'
import Workspace from './Workspace.vue'
import Sheet from './Sheet.vue'
const loaded = ref(false)
const side = ref<HTMLDialogElement>()
const collapsed = ref(localStorage.getItem('socksfp-small') === '1')
function toggle() {
  collapsed.value = !collapsed.value
  localStorage.setItem('socksfp-small', collapsed.value ? '1' : '0')
}
const groups: Page[][] = [
  ['overview', 'egresses', 'users', 'subscriptions'],
  ['connections', 'traffic'],
  ['developer', 'settings'],
]
function visit(p: Page) {
  side.value?.close()
  go(p)
}
const create = computed(
  () =>
    ['overview', 'egresses', 'users', 'subscriptions', 'developer'].includes(page.value) &&
    canEdit.value &&
    (admin.value || !['egresses', 'keys'].includes(action())),
)
async function login() {
  token.value = token.value.trim()
  await refresh()
}
const title = ref<HTMLHeadingElement>()
watch(page, async () => {
  await nextTick()
  title.value?.focus({ preventScroll: true })
})
function shortcuts(e: KeyboardEvent) {
  if (!snap.value || dialog.value || side.value?.open || !(e.metaKey || e.ctrlKey)) return
  if (e.key.toLowerCase() === 'k') {
    e.preventDefault()
    open('search')
  }
  if (e.code === 'Backslash') {
    e.preventDefault()
    toggle()
  }
}
let interval: number
async function init() {
  try {
    demo.value = (await (await fetch('/mode.json')).json()).demo
    token.value = demo.value ? 'demo' : sessionStorage.getItem('socksfp-token') || ''
    if (token.value) await login()
  } catch {
    error.value = '无法读取节点配置，请刷新重试'
  } finally {
    loaded.value = true
  }
}
onMounted(async () => {
  route()
  window.addEventListener('hashchange', route)
  window.addEventListener('keydown', shortcuts)
  await init()
  interval = window.setInterval(() => {
    if (!document.hidden && snap.value && !dialog.value && !refreshing.value) refresh()
  }, 10000)
})
onBeforeUnmount(() => {
  window.removeEventListener('hashchange', route)
  window.removeEventListener('keydown', shortcuts)
  clearInterval(interval)
})
async function reload() {
  await refresh()
  if (!error.value) notice('已更新节点数据')
}
</script>

<template>
  <div v-if="!loaded" class="centered" role="status">正在读取节点…</div>
  <main v-else-if="!snap" class="centered">
    <form class="panel login" @submit.prevent="login">
      <div class="brand"><Mark />socksfp</div>
      <h1>登录管理面板</h1>
      <label
        >管理令牌<input
          v-model="token"
          type="password"
          autocomplete="current-password"
          placeholder="输入管理令牌"
          required
          autofocus
      /></label>
      <p>
        在节点上运行 <code>socksfp token</code> 获取令牌。使用自定义数据目录时请带上
        <code>--data</code> 参数。
      </p>
      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <button class="primary" :disabled="refreshing">登录 <ArrowRight :size="17" /></button>
    </form>
  </main>
  <div v-else class="app" :class="{ collapsed }">
    <a href="#content" class="sr skip" @click.prevent="title?.focus()">跳到主要内容</a>
    <template v-for="mode in ['desktop', 'mobile']" :key="mode">
      <component
        :is="mode === 'desktop' ? 'aside' : 'dialog'"
        :ref="
          (el: unknown) => {
            if (mode === 'mobile') side = el as HTMLDialogElement
          }
        "
        class="sidebar"
        :class="mode"
        :aria-label="mode === 'desktop' ? '主导航' : '页面菜单'"
        @click.self="mode === 'mobile' && side?.close()"
      >
        <div class="sidenav">
          <div class="brand">
            <Mark /><span>socksfp</span
            ><button v-if="mode === 'mobile'" class="icon" aria-label="关闭菜单" @click="side?.close()">
              <X />
            </button>
          </div>
          <nav aria-label="功能">
            <div v-for="(group, i) in groups" :key="i" class="navgroup">
              <div class="navtitle">{{ ['管理', '监控', '系统'][i] }}</div>
              <a
                v-for="p in group"
                :key="p"
                :href="'#' + p"
                :title="pages[p][0]"
                :aria-current="p === page ? 'page' : undefined"
                @click.prevent="visit(p)"
              >
                <component :is="pages[p][1]" :size="19" /><span>{{ pages[p][0] }}</span>
              </a>
            </div>
          </nav>
          <div class="foot">
            <button class="node row" title="节点设置" @click="visit('settings')">
              <span class="node-icon"
                ><Server :size="18" /><i class="dot" :class="{ danger: error || !data.health.meter_ok }"></i
              ></span>
              <span
                >{{ demo ? '本地演示' : '本机节点' }}<small>socksfp v{{ data.health.version }}</small></span
              >
              <ChevronRight :size="15" />
            </button>
          </div>
        </div>
      </component>
    </template>
    <div class="stage">
      <header class="toolbar row">
        <button class="desktop icon" aria-label="折叠或展开侧栏" :aria-expanded="!collapsed" @click="toggle">
          <PanelLeft :size="19" />
        </button>
        <button class="mobile icon" aria-label="打开菜单" @click="side?.showModal()">
          <Menu :size="21" />
        </button>
        <div v-if="demo" class="mobile demo-label">演示环境</div>
        <div class="crumb row" :class="{ demo }">
          <span>控制台</span><ChevronRight :size="14" /><b>{{ pages[page][0] }}</b>
        </div>
        <div class="spacer"></div>
        <button class="search-button" aria-label="搜索用户、订阅或出口" @click="open('search')">
          <Search :size="17" /><span>搜索</span><kbd><Command :size="11" /> K</kbd>
        </button>
        <button class="icon" aria-label="刷新数据" :disabled="refreshing" @click="reload">
          <RefreshCw :size="17" :class="{ spin: refreshing }" />
        </button>
        <span class="divider"></span>
        <button class="identity" :aria-label="scope + '，查看登录信息'" @click="open('about')">
          <span><UserRound :size="17" /></span><b>{{ scope }}</b>
        </button>
      </header>
      <main id="content">
        <div v-if="error" role="alert" class="error">未能刷新，当前显示上次读取的数据。{{ error }}</div>
        <div class="row page-title">
          <h1 tabindex="-1" ref="title">{{ pages[page][0] }}</h1>
          <span
            v-if="page === 'overview'"
            class="node-state row"
            :class="{ danger: !data.health.meter_ok || error }"
            ><i class="dot"></i
            >{{
              error
                ? '连接异常'
                : !data.health.meter_ok
                  ? '计量异常'
                  : demo
                    ? '演示环境'
                    : data.health.profiles === 'ebpf'
                      ? 'eBPF 已挂载'
                      : data.health.profiles === 'socket'
                        ? 'Socket 模式'
                        : '未启用模板'
            }}</span
          >
          <div class="spacer"></div>
          <button v-if="create" class="primary" @click="open(action())">
            <Plus :size="18" /> {{ action() === 'egresses' ? '添加' : '创建' }}{{ labels[action()] }}
          </button>
        </div>
        <Overview v-if="page === 'overview'" />
        <Workspace v-else :key="page" />
      </main>
    </div>
    <Sheet
      v-if="dialog"
      :key="dialog.task + dialog.id"
      :task="dialog.task"
      :record="dialog.id"
      :payload="dialog.payload"
    />
    <div class="toast" role="status" :class="{ visible: toast }">{{ toast }}</div>
  </div>
</template>
