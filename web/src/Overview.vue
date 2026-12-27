<script setup lang="ts">
import { computed } from 'vue'
import {
  Network,
  Users,
  Ticket,
  Activity,
  ChevronRight,
  Server,
  Clock3,
  ShieldCheck,
  Globe2,
  ArrowRight,
} from '@lucide/vue'
import { data, active, subs, go, open, online, profileNames, percent, bytes, admin, date } from './model'
import Trend from './Trend.vue'
import Status from './Status.vue'
const metrics = computed(
  () =>
    [
      {
        name: '正常出口',
        icon: Network,
        n: online.value.length,
        total: data.value.egresses.length,
        link: 'egresses',
        tone: 'blue',
      },
      { name: '用户总数', icon: Users, n: data.value.users.length, link: 'users', tone: 'violet' },
      {
        name: '活跃订阅',
        icon: Ticket,
        n: active.value.length,
        total: subs.value.length,
        link: 'subscriptions',
        tone: 'teal',
      },
      {
        name: '在线连接',
        icon: Activity,
        n: data.value.connections.length,
        link: 'connections',
        tone: 'orange',
      },
    ] as const,
)
const closing = computed(() =>
  subs.value
    .filter(
      (s) => s.expires_at > data.value.health.time && s.expires_at - data.value.health.time <= 86400 * 7,
    )
    .sort((a, b) => a.expires_at - b.expires_at),
)
const profileStats = computed(() => {
  let offset = 0
  const total = data.value.accounts.reduce((a, r) => a + r.up + r.down, 0)
  const slices = Object.entries(profileNames).map(([key, label], i) => {
    const sum = data.value.accounts.filter((a) => a.profile === key).reduce((n, a) => n + a.up + a.down, 0)
    const pct = percent(sum, total)
    const seg = { label, i, pct, offset, sum }
    offset += pct
    return seg
  })
  return { total, slices }
})
</script>
<template>
  <div v-if="!data.egresses.length && admin" class="setup row">
    <Globe2 :size="30" />
    <div>
      <h2>先添加第一个出口</h2>
      <p>从本机接口选择源地址，设置独享或共享，再为用户创建订阅。</p>
    </div>
    <button class="icon" aria-label="添加第一个出口" @click="open('egresses')"><ArrowRight /></button>
  </div>
  <div class="panel metrics">
    <button v-for="m in metrics" :key="m.link" @click="go(m.link)">
      <span :class="['tile', m.tone]"><component :is="m.icon" :size="22" /></span>
      <span class="metric"
        ><span>{{ m.name }}</span
        ><strong
          >{{ m.n.toLocaleString() }}<small v-if="'total' in m"> / {{ m.total }}</small></strong
        ></span
      >
    </button>
  </div>
  <div class="dashboard">
    <Trend />
    <section class="panel share">
      <div class="row heading">
        <h2>模板流量分布</h2>
        <span class="caption">累计</span>
      </div>
      <div class="pie-content">
        <div class="donut">
          <svg aria-hidden="true" viewBox="0 0 160 160">
            <circle v-if="!profileStats.total" cx="80" cy="80" r="69" stroke="var(--track)" />
            <circle
              v-for="seg in profileStats.slices"
              :key="seg.i"
              cx="80"
              cy="80"
              r="69"
              pathLength="100"
              :class="'slice' + seg.i"
              stroke="currentColor"
              :stroke-dasharray="
                Math.max(0, seg.pct - (seg.pct === 100 ? 0 : Math.min(seg.pct / 2, 0.75))) + ' 100'
              "
              :stroke-dashoffset="-seg.offset"
            />
          </svg>
          <div>
            <b>{{ bytes(profileStats.total) }}</b><span>总流量</span>
          </div>
        </div>
        <div class="legend">
          <div v-for="seg in profileStats.slices" :key="seg.i" :title="bytes(seg.sum)">
            <i class="dot" :class="'slice' + seg.i"></i>{{ seg.label }}
            <strong>{{ seg.pct.toFixed(1) }}%</strong>
          </div>
        </div>
      </div>
    </section>
    <section class="panel exits">
      <div class="row heading">
        <h2>出口状态</h2>
        <button class="plain" @click="go('egresses')">查看全部<ChevronRight :size="15" /></button>
      </div>
      <div v-if="data.egresses.length" class="mini-table">
        <div class="exit-line small">
          <span>出口名称</span><span>出口 IP</span><span>订阅占用</span><span>状态</span>
        </div>
        <button
          v-for="e in [...data.egresses].reverse().slice(0, 5)"
          :key="e.id"
          class="exit-line"
          @click="admin ? open('egresses', e.id) : go('egresses', e.name)"
        >
          <span class="row name"><Server :size="16" />{{ e.name }}</span>
          <span class="numeric">{{ e.public_ip || e.local_ip }}</span>
          <span class="row meter"
            ><progress :value="e.occupied" :max="e.capacity"></progress>{{ e.occupied }} /
            {{ e.capacity }}</span
          >
          <Status :value="e.state">{{ ['available', 'full'].includes(e.state) ? '正常' : undefined }}</Status>
        </button>
      </div>
      <p v-else class="empty"><Server />未分配出口</p>
    </section>
    <section class="panel expiry">
      <div class="row heading">
        <h2>
          即将到期 <span class="count">{{ closing.length }}</span>
        </h2>
        <button class="plain" @click="go('subscriptions', '', 'soon')">
          7 天内<ChevronRight :size="15" />
        </button>
      </div>
      <button
        v-for="s in closing.slice(0, 5)"
        :key="s.id"
        class="expire-line row"
        @click="open('detail', s.id)"
      >
        <span class="avatar">{{ s.user.slice(0, 1) }}</span>
        <span
          ><strong>{{ s.user }}</strong
          ><small>{{ s.name }} · {{ s.egress }}</small></span
        >
        <span class="due" :title="date(s.expires_at, true) + ' UTC'"
          ><Clock3 :size="14" />{{ Math.ceil((s.expires_at - data.health.time) / 86400) }} 天后</span
        >
      </button>
      <div v-if="!closing.length" class="empty"><ShieldCheck />7 天内没有到期的订阅</div>
    </section>
  </div>
</template>
