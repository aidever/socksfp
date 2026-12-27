<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ArrowUpRight, ArrowDownLeft } from '@lucide/vue'
import { data, bytes, date, type Point } from './model'

const span = ref(24)
const hover = ref<number>()
const options = [
  { n: 24, label: '24 小时' },
  { n: 168, label: '7 天' },
  { n: 720, label: '30 天' },
]
const points = computed(() => {
  const end = Math.floor(data.value.health.time / 3600) * 3600
  const step = span.value === 24 ? 1 : span.value === 168 ? 6 : 24
  const input = new Map(data.value.traffic.map((p) => [p.hour, p]))
  return Array.from({ length: span.value / step }, (_, i) => {
    const hour = end - (span.value - i * step - 1) * 3600
    let up = 0,
      down = 0
    for (let j = 0; j < step; j++) {
      const v = input.get(hour + j * 3600)
      if (v) {
        up += v.up
        down += v.down
      }
    }
    return { hour, up, down }
  })
})
const peak = computed(() => Math.max(1000, ...points.value.flatMap((d) => [d.up, d.down])))
const unit = computed(() => Math.min(5, Math.floor(Math.log10(peak.value) / 3)))
const gap = computed(() => {
  const raw = peak.value / 1000 ** unit.value / 4
  const base = 10 ** Math.floor(Math.log10(raw))
  return [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find((n) => n * base >= raw)! * base
})
const x = (i: number) => (1000 * i) / (points.value.length - 1)
const y = (n: number) => 200 - (n * 50) / (gap.value * 1000 ** unit.value)
function line(k: 'up' | 'down') {
  // Local cubic interpolation keeps each segment within its observed range.
  return points.value
    .map((p, i, a) => {
      if (!i) return 'M0 ' + y(p[k])
      const dx = (x(i) - x(i - 1)) / 2.6
      return (
        ' C' +
        (x(i - 1) + dx) +
        ' ' +
        y(a[i - 1][k]) +
        ' ' +
        (x(i) - dx) +
        ' ' +
        y(p[k]) +
        ' ' +
        x(i) +
        ' ' +
        y(p[k])
      )
    })
    .join('')
}
const totals = computed(() =>
  points.value.reduce((a, p) => ({ up: a.up + p.up, down: a.down + p.down }), { up: 0, down: 0 }),
)
const current = computed(() => (hover.value === undefined ? undefined : points.value[hover.value]))
const tick = (p: Point) =>
  span.value === 24 ? date(p.hour, true).slice(11) : date(p.hour).slice(5).replace('-', '/')
function move(e: PointerEvent) {
  const box = (e.currentTarget as HTMLElement).getBoundingClientRect()
  hover.value = Math.min(
    points.value.length - 1,
    Math.max(0, Math.round(((e.clientX - box.x) / box.width) * (points.value.length - 1))),
  )
}
function step(n: number) {
  hover.value = Math.max(0, Math.min(points.value.length - 1, (hover.value ?? 0) + n))
}
watch(span, () => (hover.value = undefined))
</script>
<template>
  <section class="panel trend">
    <div class="row heading">
      <h2>流量趋势</h2>
      <div class="segmented" role="group" aria-label="统计范围">
        <button v-for="item in options" :key="item.n" :aria-pressed="span === item.n" @click="span = item.n">
          {{ item.label }}
        </button>
      </div>
    </div>
    <div class="totals row">
      <div>
        <ArrowDownLeft class="download" :size="16" />下载 <b>{{ bytes(totals.down) }}</b>
      </div>
      <div>
        <ArrowUpRight class="upload" :size="16" />上传 <b>{{ bytes(totals.up) }}</b>
      </div>
    </div>
    <div
      class="plot"
      role="group"
      tabindex="0"
      aria-label="流量图，按左右方向键逐点查看 UTC 数据"
      @pointermove="move"
      @pointerleave="hover = undefined"
      @blur="hover = undefined"
      @keydown.left.prevent="step(-1)"
      @keydown.right.prevent="step(1)"
      @keydown.esc="hover = undefined"
    >
      <div v-for="n in [4, 3, 2, 1, 0]" :key="n" class="gridline" :style="{ top: (4 - n) * 25 + '%' }">
        <span>{{
          n ? Number((gap * n).toPrecision(3)) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB', 'PB'][unit] : 0
        }}</span>
      </div>
      <svg viewBox="0 0 1000 200" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id="area" x2="0" y2="1">
            <stop stop-color="var(--chart-a)" stop-opacity=".21" />
            <stop offset="1" stop-color="var(--chart-a)" stop-opacity=".015" />
          </linearGradient>
          <linearGradient id="areaUp" x2="0" y2="1">
            <stop stop-color="var(--chart-b)" stop-opacity=".16" />
            <stop offset="1" stop-color="var(--chart-b)" stop-opacity=".02" />
          </linearGradient>
        </defs>
        <path :d="line('down') + ' L1000 200 H0 Z'" fill="url(#area)" />
        <path :d="line('up') + ' L1000 200 H0 Z'" fill="url(#areaUp)" />
        <path
          v-for="k in ['down', 'up'] as const"
          :key="k"
          :class="k === 'down' ? 'download' : 'upload'"
          :d="line(k)"
          vector-effect="non-scaling-stroke"
          stroke="currentColor"
          stroke-width="2.6"
          stroke-linecap="round"
          fill="none"
        />
      </svg>
      <div class="axis">
        <span v-for="n in 7" :key="n">{{
          tick(points[Math.round(((points.length - 1) * (n - 1)) / 6)])
        }}</span>
      </div>
      <div v-if="current && hover !== undefined" class="crosshair" :style="{ left: x(hover) / 10 + '%' }">
        <i class="pin download" :style="{ top: y(current.down) / 2 + '%' }"></i>
        <i class="pin upload" :style="{ top: y(current.up) / 2 + '%' }"></i>
        <div class="tooltip" :class="{ end: x(hover) > 500 }">
          <small>{{ date(current.hour, true).slice(5) }} UTC</small>
          <span>下载 {{ bytes(current.down) }}</span>
          <span>上传 {{ bytes(current.up) }}</span>
        </div>
      </div>
      <span class="sr" aria-live="polite">{{
        current
          ? date(current.hour, true) + ' 下载 ' + bytes(current.down) + ' 上传 ' + bytes(current.up)
          : ''
      }}</span>
    </div>
  </section>
</template>
