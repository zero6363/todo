<script setup lang="ts">
/**
 * 独立提醒窗的根组件（窗口 label = reminder）。
 * 屏幕右下角一张张往上叠；高度自己量好再让 Rust 把窗口贴到工作区右下角。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watchEffect } from 'vue'
import { NConfigProvider, dateZhCN, zhCN } from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event'
import ReminderCard from './ReminderCard.vue'
import { api, isTauri } from '@/api'
import type { Settings, Task } from '@/api/types'
import { ACCENTS, buildTheme, type AccentKey } from '@/theme/theme'

const DEFAULT: Settings = {
  nagOn: true,
  nagEvery: 30,
  snoozeSet: [10, 30, 60],
  defaultRemind: 15,
  defaultClock: '14:00',
  morningClock: '08:00',
  accent: 'teal',
  startView: 'all'
}

const settings = ref<Settings>({ ...DEFAULT })
const items = ref<Task[]>([])
const nowTs = ref(Date.now())
const panelEl = ref<HTMLElement | null>(null)

const accent = computed<AccentKey>(() => {
  const k = settings.value.accent as AccentKey
  return k && Object.prototype.hasOwnProperty.call(ACCENTS, k) ? k : 'teal'
})
const theme = computed(() => buildTheme(accent.value))
const uiLocale = { ...zhCN, DatePicker: { ...zhCN.DatePicker, now: '今天' } }
const dateLocale = dateZhCN

watchEffect(() => {
  for (const [k, v] of Object.entries(theme.value.cssVars)) {
    document.documentElement.style.setProperty(k, v)
  }
})

let ticker: number | undefined
let poller: number | undefined
let ro: ResizeObserver | null = null
let unlisten: UnlistenFn | null = null
let raf = 0

/** 新来的一批放最上面；同 id 的用新数据替换，不重复堆 */
function upsert(list: Task[]) {
  const byId = new Map(items.value.map((t) => [t.id, t]))
  for (const t of list) byId.set(t.id, t)
  const fresh = list.map((t) => byId.get(t.id)!).filter(Boolean)
  const rest = items.value.filter((t) => !list.some((x) => x.id === t.id))
  items.value = [...fresh, ...rest]
  scheduleSync()
}

function remove(id: number) {
  items.value = items.value.filter((t) => t.id !== id)
  scheduleSync()
}

async function notifyMain() {
  if (!isTauri) return
  try {
    await emit('tasks-changed')
  } catch {
    /* 主窗没开也不影响 */
  }
}

function scheduleSync() {
  if (raf) cancelAnimationFrame(raf)
  raf = requestAnimationFrame(() => {
    raf = 0
    void sync()
  })
}

async function sync() {
  await nextTick()
  if (!isTauri) return
  if (!items.value.length) {
    try {
      await invoke('hide_reminder')
    } catch {
      /* 窗口还没建好时忽略 */
    }
    return
  }
  const h = panelEl.value ? Math.ceil(panelEl.value.getBoundingClientRect().height) : 0
  try {
    if (h > 32) await invoke('layout_reminder', { height: h })
    else await invoke('hide_reminder')
  } catch {
    /* 窗口还没建好时忽略 */
  }
}

async function onDone(id: number) {
  await api.toggleTask(id, true)
  remove(id)
  await notifyMain()
}

async function onSnooze(id: number, minutes: number) {
  await api.snoozeTask(id, minutes)
  remove(id)
  await notifyMain()
}

async function onResched(id: number, date: string | null, time: string | null) {
  await api.rescheduleTask(id, date, time)
  remove(id)
  await notifyMain()
}

function onDismiss(id: number) {
  remove(id)
}

/** 别处改了/删了任务，卡片要跟着消失（每 5 秒对一次库） */
async function reconcile() {
  if (!isTauri || !items.value.length) return
  try {
    const b = await api.bootstrap()
    const now = Date.now()
    const next: Task[] = []
    for (const it of items.value) {
      const t = b.tasks.find((x) => x.id === it.id)
      if (!t || t.completed) continue
      const at = t.remindAt ? new Date(t.remindAt.replace(' ', 'T')).getTime() : null
      if (at === null || at > now) continue
      next.push(t)
    }
    const changed =
      next.length !== items.value.length ||
      next.some((t, i) => t.updatedAt !== items.value[i].updatedAt)
    if (changed) {
      items.value = next
      scheduleSync()
    }
  } catch {
    /* 读失败就下一轮再对 */
  }
}

onMounted(async () => {
  document.documentElement.classList.add('is-panel')
  ticker = window.setInterval(() => (nowTs.value = Date.now()), 20000)

  try {
    const b = await api.bootstrap()
    settings.value = b.settings
  } catch {
    /* 用默认值兜底 */
  }

  ro = new ResizeObserver(() => scheduleSync())
  if (panelEl.value) ro.observe(panelEl.value)

  if (isTauri) {
    try {
      const missed = await api.pendingReminders()
      if (missed.length) items.value = missed
    } catch {
      /* 冷启动没有漏掉的提醒是正常的 */
    }
    unlisten = await listen<Task[]>('reminder', (e) => upsert(e.payload))
  } else {
    // 浏览器里看叠加效果
    const { demoReminders } = await import('@/api/mock')
    items.value = demoReminders(3)
  }

  await nextTick()
  scheduleSync()
  poller = window.setInterval(() => void reconcile(), 5000)
})

onBeforeUnmount(() => {
  if (ticker) clearInterval(ticker)
  if (poller) clearInterval(poller)
  ro?.disconnect()
  unlisten?.()
})
</script>

<template>
  <NConfigProvider :theme-overrides="theme.overrides" :locale="uiLocale" :date-locale="dateLocale">
    <div ref="panelEl" class="panel">
      <ReminderCard
        v-for="t in items"
        :key="t.id"
        inline
        :task="t"
        :settings="settings"
        :now-ts="nowTs"
        :queue-count="0"
        @done="onDone"
        @snooze="onSnooze"
        @reschedule="onResched"
        @dismiss="onDismiss"
      />
    </div>
  </NConfigProvider>
</template>

<style scoped>
.panel {
  padding: 16px;
  display: flex;
  flex-direction: column;
  gap: 10px;
  width: 428px;
}
.panel :deep(.card) {
  box-shadow: 0 1px 2px rgba(15, 23, 35, 0.08), 0 10px 24px -12px rgba(15, 23, 35, 0.32);
}
</style>
