<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { NInputNumber, NTimePicker } from 'naive-ui'
import type { Settings, Task } from '@/api/types'
import { addDays, diffDays, elapsedText, hm, humanDate, weekdayLabel, ymd } from '@/lib/date'
import { effectiveAt, effectiveDate, effectiveTime } from '@/lib/taskTime'
import { repeatLabel } from '@/lib/repeat'

const props = defineProps<{
  task: Task
  settings: Settings
  nowTs: number
  queueCount: number
  /** 独立提醒窗里用：不固定定位，交给外层竖排 */
  inline?: boolean
}>()

const emit = defineEmits<{
  (e: 'done', id: number): void
  (e: 'snooze', id: number, minutes: number): void
  (e: 'reschedule', id: number, date: string | null, time: string | null): void
  (e: 'dismiss', id: number): void
}>()

const menuOpen = ref(false)
const reschedOpen = ref(false)
const date = ref<string | null>(null)
const time = ref<string | null>(null)
const busy = ref(false)
const customDays = ref<number | null>(0)
const customHours = ref<number | null>(1)
const customMins = ref<number | null>(0)

onMounted(() => {
  // 浏览器预览用的直达状态，正式运行时 hash 为空
  if (location.hash.includes('snooze')) menuOpen.value = true
  if (location.hash.includes('resched')) reschedOpen.value = true
})

const now = computed(() => new Date(props.nowTs))
const today = computed(() => ymd(now.value))

watch(
  () => props.task.id,
  () => {
    menuOpen.value = false
    reschedOpen.value = false
    const t = props.task
    const nowD = new Date(props.nowTs)
    const todayStr = ymd(nowD)
    const dueDate = effectiveDate(t)
    const dueTime = effectiveTime(t) ?? props.settings.defaultClock
    const candidate = dueDate ? new Date(`${dueDate}T${dueTime}:00`) : null
    // 逾期/未排时间的任务，默认给一个真正在未来的时间，避免点“就这个时间”后仍然逾期。
    if (!candidate || candidate.getTime() <= nowD.getTime() + 60000) {
      const next = new Date(nowD.getTime() + 30 * 60000)
      date.value = ymd(next)
      time.value = hm(next)
    } else {
      date.value = dueDate && dueDate >= todayStr ? dueDate : todayStr
      time.value = dueTime
    }
  },
  { immediate: true }
)

const late = computed(() => {
  const at = effectiveAt(props.task)
  return at !== null && at < props.nowTs
})

const lateText = computed(() => {
  const t = props.task
  if (!late.value) return ''
  const date = effectiveDate(t)
  if (!date) return ''
  return `逾期 ${elapsedText(`${date} ${effectiveTime(t) || '23:59'}:00`, now.value)}`
})

const whenText = computed(() => {
  const date = effectiveDate(props.task)
  if (!date) return '未排时间'
  const time = effectiveTime(props.task)
  return `${humanDate(date, now.value)}${time ? ' ' + time : ''}`
})

const previewText = computed(
  () => `${humanDate(date.value, now.value)}${time.value ? ' ' + time.value : ''}`
)

const reschedPast = computed(() => {
  if (!date.value || !time.value) return false
  return new Date(`${date.value}T${time.value}:00`).getTime() <= props.nowTs
})

/** 提醒窗里不弹日历（小窗会被裁），直接给未来 8 天的一排 */
const dayChips = computed(() => {
  const out: Array<{ s: string; label: string }> = []
  for (let i = 0; i < 8; i++) {
    const s = addDays(today.value, i)
    const label = i === 0 ? '今天' : i === 1 ? '明天' : i === 2 ? '后天' : weekdayLabel(s)
    out.push({ s, label })
  }
  return out
})

/** 改时间的快捷档：点一下就把日期/钟点填好，下面预览会跟着变 */
const quickTimes = computed(() => {
  const n = new Date(props.nowTs)
  const rel = (mins: number) => {
    const d = new Date(n.getTime() + mins * 60000)
    return { date: ymd(d), time: hm(d) }
  }
  return [
    { label: '明天 09:00', date: addDays(today.value, 1), time: '09:00' },
    { label: '半小时后', ...rel(30) },
    { label: '1 小时后', ...rel(60) },
    { label: '2 小时后', ...rel(120) },
    { label: '一天后', ...rel(1440) },
    { label: '两天后', ...rel(2880) }
  ]
})

function pickQuick(q: { date: string; time: string }) {
  date.value = q.date
  time.value = q.time
}

function snoozeLabel(m: number) {
  return m >= 1440 ? `${Math.round(m / 1440)} 天后` : m >= 60 && m % 60 === 0 ? `${m / 60} 小时后` : `${m} 分钟后`
}

/** 卡片外面常驻的一键延迟，跟随设置里的前三个稍后档位 */
const quickSnoozes = computed(() =>
  [...new Set((props.settings.snoozeSet || []).filter((m) => m > 0))]
    .slice(0, 3)
    .map((m) => ({
      minutes: m,
      label: snoozeLabel(m).replace(/后$/, ''),
      title: `延后到 ${snoozeAt(m)}`
    }))
)

/** 把一个时刻写成人话：今天 14:09 / 明天 08:00 / 12月6日 周日 16:20 */
function fmtInstant(d: Date) {
  const day = ymd(d)
  const diff = diffDays(ymd(new Date(props.nowTs)), day)
  const clock = hm(d)
  if (diff === 0) return `今天 ${clock}`
  if (diff === 1) return `明天 ${clock}`
  return `${d.getMonth() + 1}月${d.getDate()}日 ${weekdayLabel(day)} ${clock}`
}

function snoozeAt(m: number) {
  return fmtInstant(new Date(props.nowTs + m * 60000))
}

const customMinutes = computed(() =>
  Math.max(0, (customDays.value || 0) * 1440 + (customHours.value || 0) * 60 + (customMins.value || 0))
)

const customPreview = computed(() => fmtInstant(new Date(props.nowTs + customMinutes.value * 60000)))

const morningInstant = computed(() => {
  const d = new Date(props.nowTs)
  d.setDate(d.getDate() + 1)
  const [h, m] = (props.settings.morningClock || '08:00').split(':').map(Number)
  d.setHours(Number.isFinite(h) ? h : 8, Number.isFinite(m) ? m : 0, 0, 0)
  return d
})
const morningMinutes = computed(() =>
  Math.max(1, Math.round((morningInstant.value.getTime() - props.nowTs) / 60000))
)
const morningText = computed(() => `明天 ${hm(morningInstant.value)}`)

function markBusy() {
  busy.value = true
  // 父组件 API 失败时没人关卡片，5 秒后复位，避免按钮永久禁用
  window.setTimeout(() => (busy.value = false), 5000)
}

function doSnooze(m: number) {
  markBusy()
  emit('snooze', props.task.id, m)
}

function openResched() {
  reschedOpen.value = true
  menuOpen.value = false
}

function confirmResched() {
  if (reschedPast.value) return
  markBusy()
  emit('reschedule', props.task.id, date.value, time.value)
}
</script>

<template>
  <div class="wrap" :class="{ inline }">
    <div class="card">
      <div class="stripe" />
      <div class="head">
        <span class="bell">
          <svg viewBox="0 0 16 16" aria-hidden="true">
            <path d="M8 1.9a4.1 4.1 0 00-4.1 4.1c0 3.1-1.2 4-1.2 4h10.6s-1.2-.9-1.2-4A4.1 4.1 0 008 1.9z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round" />
            <path d="M6.4 12.4a1.7 1.7 0 003.2 0" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
          </svg>
        </span>
        <span class="when num">{{ whenText }}</span>
        <span v-if="late" class="late">{{ lateText }}</span>
        <span class="spacer" />
        <button class="icon-btn" title="收起" @click="$emit('dismiss', task.id)">
          <svg viewBox="0 0 14 14"><path d="M4 4l6 6M10 4l-6 6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" /></svg>
        </button>
      </div>

      <div class="body">
        <div class="title">{{ task.title }}</div>
        <div v-if="task.notes" class="notes">{{ task.notes }}</div>
        <div class="badges">
          <span v-if="task.repeatRule" class="badge">{{ repeatLabel(task.repeatRule) }}</span>
          <span v-if="task.listName" class="badge dim">{{ task.listName }}</span>
          <span v-if="task.deferCount > 0" class="badge warn">第 {{ task.deferCount }} 次延期</span>
        </div>
      </div>

      <div v-if="menuOpen && !reschedOpen" class="snooze">
        <div class="snooze-h">稍后提醒</div>
        <button
          v-for="m in settings.snoozeSet"
          :key="m"
          class="snooze-item"
          :disabled="busy"
          @click="doSnooze(m)"
        >
          <span>{{ snoozeLabel(m) }}</span>
          <span class="num at">{{ snoozeAt(m) }}</span>
        </button>
        <button class="snooze-item" :disabled="busy" @click="doSnooze(morningMinutes)">
          <span>明天早上</span>
          <span class="num at">{{ morningText }}</span>
        </button>

        <div class="sc">
          <div class="sc-h">自定义</div>
          <div class="sc-row">
            <NInputNumber v-model:value="customDays" :min="0" :max="60" size="small" class="sc-n" />
            <span class="sc-u">天</span>
            <NInputNumber v-model:value="customHours" :min="0" :max="23" size="small" class="sc-n" />
            <span class="sc-u">时</span>
            <NInputNumber v-model:value="customMins" :min="0" :max="59" size="small" class="sc-n" />
            <span class="sc-u">分</span>
          </div>
          <div class="sc-preview">
            <template v-if="customMinutes > 0">
              → <b>{{ customPreview }}</b> 提醒
            </template>
            <template v-else>填一个时长，这里会算出具体是哪天几点</template>
          </div>
          <button class="btn primary sc-go" :disabled="busy || customMinutes <= 0" @click="doSnooze(customMinutes)">
            就这个时间
          </button>
        </div>
      </div>

      <div v-if="reschedOpen" class="resched">
        <div class="resched-h">改到什么时候</div>
        <div class="qtimes">
          <button
            v-for="q in quickTimes"
            :key="q.label"
            class="qchip"
            :class="{ on: date === q.date && time === q.time }"
            @click="pickQuick(q)"
          >
            {{ q.label }}
          </button>
        </div>
        <div class="days">
          <button
            v-for="d in dayChips"
            :key="d.s"
            class="qchip"
            :class="{ on: date === d.s }"
            @click="date = d.s"
          >
            {{ d.label }}
          </button>
        </div>
        <div class="pickers">
          <NTimePicker
            :formatted-value="time as any"
            format="HH:mm"
            value-format="HH:mm"
            size="small"
            placeholder="时间"
            class="tp"
            @update:formatted-value="(v: any) => (time = v)"
          />
        </div>
        <div class="clocks">
          <button v-for="c in ['09:00', '14:00', '18:00', '20:00']" :key="c" class="qchip num" :class="{ on: time === c }" @click="time = c">{{ c }}</button>
        </div>
        <div class="resched-hint" :class="{ bad: reschedPast }">
          <template v-if="reschedPast">时间已过，请选择之后的时间</template>
          <template v-else>将改到 <b>{{ previewText }}</b>，到点重新提醒</template>
        </div>
        <div class="resched-act">
          <button class="btn primary" :disabled="busy || reschedPast" @click="confirmResched">就这个时间</button>
          <button class="btn text" @click="reschedOpen = false">返回</button>
        </div>
      </div>

      <div v-if="!reschedOpen" class="actionzone">
        <div v-if="!menuOpen" class="quickbar">
          <span class="qb-label">
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <circle cx="8" cy="8" r="5.6" fill="none" stroke="currentColor" stroke-width="1.2" />
              <path d="M8 4.8V8l2.2 1.4" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
            快捷延后
          </span>
          <div class="qb-seg">
            <button
              v-for="q in quickSnoozes"
              :key="q.minutes"
              class="qb-btn"
              :disabled="busy"
              :title="q.title"
              @click="doSnooze(q.minutes)"
            >
              {{ q.label }}
            </button>
          </div>
        </div>

        <div class="acts">
          <button class="btn done" :class="menuOpen ? 'ghost' : 'primary'" :disabled="busy" @click="markBusy(); $emit('done', task.id)">完成</button>
          <button class="btn ghost" :class="{ active: menuOpen }" title="更多稍后选项" @click="menuOpen = !menuOpen">
            稍后提醒
            <svg class="chev" :class="{ up: menuOpen }" viewBox="0 0 10 10"><path d="M2.5 4l2.5 2.5L7.5 4" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round" /></svg>
          </button>
          <button class="btn text" title="修改任务的日期和钟点" @click="openResched">改任务时间</button>
        </div>
      </div>

      <div v-if="queueCount > 0" class="queue">还有 {{ queueCount }} 条提醒排着</div>
    </div>
  </div>
</template>

<style scoped>
.wrap {
  position: fixed;
  right: 18px;
  bottom: 18px;
  z-index: 60;
  width: 396px;
  animation: rise 0.18s ease-out;
}
.wrap.inline {
  position: static;
  right: auto;
  bottom: auto;
  width: 100%;
  animation: none;
}
@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
}
.card {
  position: relative;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 12px;
  box-shadow: var(--shadow-float);
  overflow: hidden;
}
.stripe {
  height: 2px;
  background: var(--accent);
  opacity: 0.75;
}
.head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 10px 0 14px;
}
.bell {
  color: var(--accent);
  display: grid;
  place-items: center;
}
.bell svg {
  width: 14px;
  height: 14px;
}
.when {
  font-size: 12px;
  color: var(--ink-2);
}
.late {
  font-size: 11px;
  color: var(--down);
  background: rgba(192, 69, 60, 0.09);
  border-radius: 4px;
  padding: 0 6px;
  line-height: 18px;
}
.spacer {
  flex: 1;
}
.icon-btn {
  width: 24px;
  height: 24px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
}
.icon-btn:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.icon-btn svg {
  width: 13px;
  height: 13px;
}
.body {
  padding: 6px 14px 12px;
}
.title {
  font-size: 17px;
  font-weight: 600;
  line-height: 1.35;
  color: var(--ink-1);
}
.notes {
  font-size: 12.5px;
  color: var(--ink-2);
  margin-top: 4px;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.badges {
  display: flex;
  gap: 6px;
  margin-top: 8px;
  flex-wrap: wrap;
}
.badge {
  font-size: 11px;
  color: var(--ink-2);
  background: var(--panel-2);
  border-radius: 4px;
  padding: 1px 6px;
}
.badge.dim {
  color: var(--ink-3);
}
.badge.warn {
  color: var(--warn);
  background: rgba(183, 122, 22, 0.09);
}
.actionzone {
  border-top: 1px solid var(--hair);
}
.quickbar {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 12px;
  background: var(--panel-2);
  border-bottom: 1px solid var(--hair);
}
.qb-label {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: var(--ink-3);
}
.qb-label svg {
  width: 12px;
  height: 12px;
}
.qb-seg {
  display: inline-flex;
  margin-left: auto;
  overflow: hidden;
  border: 1px solid var(--hair-2);
  border-radius: var(--r-control);
  background: var(--bg);
}
.qb-btn {
  height: 24px;
  padding: 0 10px;
  border: 0;
  background: transparent;
  color: var(--ink-2);
  font-size: 11.5px;
  cursor: default;
  transition: background 0.12s, color 0.12s;
}
.qb-btn + .qb-btn {
  border-left: 1px solid var(--hair-2);
}
.qb-btn:hover:not(:disabled) {
  background: var(--accent-soft);
  color: var(--accent);
}
.qb-btn:disabled {
  opacity: 0.55;
}
.acts {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 12px 12px;
}
.btn {
  height: 30px;
  border-radius: 6px;
  font-size: 12.5px;
  padding: 0 14px;
  border: 1px solid transparent;
  cursor: default;
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.btn.primary {
  background: var(--accent);
  color: #fff;
  font-weight: 500;
}
.acts .btn.done {
  flex: 1;
  max-width: 176px;
  justify-content: center;
}
.acts .btn.text {
  margin-left: auto;
}
.btn.primary:hover {
  background: var(--accent-hover);
}
.btn.primary:disabled {
  opacity: 0.6;
}
.btn.ghost {
  border-color: var(--border);
  background: transparent;
  color: var(--ink-1);
}
.btn.ghost:hover,
.btn.ghost.active {
  background: var(--hover);
}
.btn.text {
  background: transparent;
  color: var(--ink-2);
  padding: 0 8px;
}
.btn.text:hover {
  color: var(--ink-1);
  background: var(--hover);
}
.chev {
  width: 10px;
  height: 10px;
  transition: transform 0.15s;
}
.chev.up {
  transform: rotate(180deg);
}
.snooze {
  border-top: 1px solid var(--hair);
  padding: 6px;
  background: var(--panel-2);
  animation: rise 0.14s ease-out;
}
.snooze-h {
  font-size: 10.5px;
  letter-spacing: 0.12em;
  color: var(--ink-3);
  padding: 4px 8px 6px;
}
.snooze-item {
  width: 100%;
  height: 32px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--ink-1);
  font-size: 12.5px;
  cursor: default;
}
.snooze-item:hover {
  background: var(--bg);
}
.snooze-item .at {
  font-size: 11.5px;
  color: var(--ink-3);
}
.snooze-item.more {
  color: var(--ink-2);
  margin-top: 2px;
  border-radius: 6px;
}
.sc {
  margin: 8px 0 2px;
  padding: 8px 8px 10px;
  border-top: 1px solid var(--hair);
  border-bottom: 1px solid var(--hair);
}
.sc-h {
  font-size: 10.5px;
  letter-spacing: 0.12em;
  color: var(--ink-3);
  margin-bottom: 8px;
}
.sc-row {
  display: flex;
  align-items: center;
  gap: 5px;
}
.sc-n {
  width: 86px;
}
.sc-u {
  font-size: 11.5px;
  color: var(--ink-3);
  margin-right: 3px;
}
.sc-preview {
  margin-top: 8px;
  font-size: 11.5px;
  color: var(--ink-2);
  line-height: 1.4;
}
.sc-preview b {
  font-family: var(--font-num);
  font-weight: 600;
  color: var(--ink-1);
}
.sc-go {
  margin-top: 8px;
  width: 100%;
  justify-content: center;
}
.resched {
  border-top: 1px solid var(--hair);
  padding: 10px 12px 12px;
  background: var(--panel-2);
  animation: rise 0.14s ease-out;
}
.resched-h {
  font-size: 10.5px;
  letter-spacing: 0.12em;
  color: var(--ink-3);
  margin-bottom: 8px;
}
.qtimes {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 5px;
  margin-bottom: 6px;
}
.qtimes .qchip,
.days .qchip {
  text-align: center;
}
.days {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 5px;
  margin-bottom: 8px;
}
.quick,
.clocks {
  display: flex;
  gap: 5px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.qchip {
  border: 1px solid var(--hair-2);
  background: var(--bg);
  color: var(--ink-2);
  font-size: 11.5px;
  border-radius: 999px;
  padding: 2px 10px;
  cursor: default;
}
.qchip:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.qchip.on {
  background: var(--accent-soft);
  border-color: transparent;
  color: var(--accent);
}
.pickers {
  display: flex;
  gap: 8px;
  margin-bottom: 8px;
}
.dp {
  flex: 1;
}
.tp {
  width: 108px;
  flex: 0 0 108px;
}
.resched-act {
  display: flex;
  align-items: center;
  gap: 4px;
  margin-top: 10px;
}
.resched-hint {
  font-size: 11.5px;
  color: var(--ink-2);
  margin: 2px 0 6px;
}
.resched-hint b {
  font-weight: 600;
  color: var(--ink-1);
}
.resched-hint.bad {
  color: var(--down);
}
.queue {
  border-top: 1px solid var(--hair);
  padding: 6px 14px;
  font-size: 11px;
  color: var(--ink-3);
  background: var(--bg);
}
</style>
