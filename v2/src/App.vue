<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch, watchEffect } from 'vue'
import { NConfigProvider, dateZhCN, zhCN } from 'naive-ui'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import TitleBar from '@/components/TitleBar.vue'
import SideRail from '@/components/SideRail.vue'
import QuickAdd from '@/components/QuickAdd.vue'
import TaskList from '@/components/TaskList.vue'
import DetailPanel from '@/components/DetailPanel.vue'
import ReminderCard from '@/components/ReminderCard.vue'
import SettingsDialog from '@/components/SettingsDialog.vue'
import EmptyState from '@/components/EmptyState.vue'
import { ACCENTS, buildTheme, type AccentKey } from '@/theme/theme'
import { api, isTauri } from '@/api'
import {
  counts,
  currentTitle,
  dismissReminder,
  enqueueReminders,
  load,
  removeTask,
  rescheduleTask,
  select,
  selected,
  snoozeTask,
  startClock,
  state,
  toggleTask,
  visibleTasks
} from '@/stores/app'
import { ymd } from '@/lib/date'

const accent = computed<AccentKey>(() => {
  const k = state.settings.accent as AccentKey
  return k && Object.prototype.hasOwnProperty.call(ACCENTS, k) ? k : 'teal'
})
const theme = computed(() => buildTheme(accent.value))

watchEffect(() => {
  for (const [k, v] of Object.entries(theme.value.cssVars)) {
    document.documentElement.style.setProperty(k, v)
  }
})

const now = computed(() => new Date(state.nowTs))
const top = computed(() => state.reminders[0] ?? null)

const subtitle = computed(() => {
  const list = visibleTasks.value
  if (state.filter.kind === 'done') return `${list.length} 条已完成`
  const late = list.filter((t) => {
    if (!t.dueDate) return false
    return new Date(`${t.dueDate}T${t.dueTime || '23:59'}:00`).getTime() < state.nowTs
  }).length
  return late > 0 ? `${list.length} 项未完成 · ${late} 项已逾期` : `${list.length} 项未完成`
})

const stamp = computed(() => {
  const d = now.value
  const w = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'][d.getDay()]
  return `${String(d.getMonth() + 1).padStart(2, '0')}.${String(d.getDate()).padStart(2, '0')} ${w}`
})

let unlisten: (() => void) | null = null
let unlistenChanged: UnlistenFn | null = null
const quickAdd = ref<{ focus: () => void; closeTiming: () => void } | null>(null)

watch(
  () => state.settingsOpen,
  (open) => {
    if (open) quickAdd.value?.closeTiming()
  }
)

function focusAdd() {
  if (state.filter.kind === 'done') state.filter = { kind: 'today' }
  quickAdd.value?.focus()
}

function isTyping(el: EventTarget | null) {
  const t = el as HTMLElement | null
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (state.settingsOpen) state.settingsOpen = false
    else select(null)
    return
  }
  if (
    !state.settingsOpen &&
    !isTyping(e.target) &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    e.key.toLowerCase() === 'n'
  ) {
    e.preventDefault()
    focusAdd()
  }
}

onMounted(async () => {
  document.addEventListener('keydown', onKey)
  if (isTauri) document.addEventListener('contextmenu', (e) => e.preventDefault())
  startClock()
  await load()

  if (isTauri) {
    // 提醒卡片住在独立的置顶小窗里；主窗口只负责列表，收到变更就刷新
    unlistenChanged = await listen('tasks-changed', () => {
      void load()
    })
    return
  }

  try {
    const missed = await api.pendingReminders()
    if (missed.length) enqueueReminders(missed)
  } catch {
    /* 首启没有待办提醒是正常的 */
  }
  unlisten = await api.onReminder((list) => enqueueReminders(list))

  // 浏览器预览：file:///...#reminder 直接看提醒卡片
  {
    const h = location.hash
    if (h.includes('reminder')) {
      const { demoReminder } = await import('@/api/mock')
      const t = demoReminder()
      if (t) enqueueReminders([t])
    }
    const m = h.match(/select=(\d+)/)
    if (m) select(Number(m[1]))
    if (h.includes('settings')) state.settingsOpen = true
    const am = h.match(/accent=(teal|indigo|ink|white)/)
    if (am) state.settings.accent = am[1]
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKey)
  unlisten?.()
  unlistenChanged?.()
})

const todayTip = computed(() => `今天 ${counts.value.today} 件 · ${ymd(now.value)}`)
</script>

<template>
  <NConfigProvider :theme-overrides="theme.overrides" :locale="zhCN" :date-locale="dateZhCN">
    <div class="app">
      <TitleBar />

      <div class="main">
        <SideRail @settings="state.settingsOpen = true" />

        <section class="content">
          <header class="page">
            <div class="pt">
              <h1>{{ currentTitle }}</h1>
              <p class="sub">{{ subtitle }}</p>
            </div>
            <div class="stamp num" :title="todayTip">{{ stamp }}</div>
          </header>

          <div class="qa-wrap">
            <QuickAdd ref="quickAdd" />
          </div>

          <div v-if="state.error" class="err">{{ state.error }}</div>

          <div class="listwrap">
            <div v-if="state.loading" class="skel">
              <div v-for="i in 6" :key="i" class="skel-row">
                <div class="skel-t" />
                <div class="skel-b">
                  <div class="skel-l1" />
                  <div class="skel-l2" />
                </div>
              </div>
            </div>
            <TaskList
              v-else
              :tasks="visibleTasks"
              :kind="state.filter.kind"
              :now-ts="state.nowTs"
              :selected-id="state.selectedId"
              @select="select($event)"
              @toggle="(id, done) => toggleTask(id, done)"
            >
              <template #empty>
                <EmptyState :kind="state.filter.kind" />
              </template>
            </TaskList>
          </div>
        </section>

        <DetailPanel
          :task="selected"
          :now-ts="state.nowTs"
          @close="select(null)"
          @select="select($event)"
          @add="focusAdd"
        />
      </div>

      <ReminderCard
        v-if="top && !isTauri"
        :key="top.id"
        :task="top"
        :settings="state.settings"
        :now-ts="state.nowTs"
        :queue-count="state.reminders.length - 1"
        @done="(id) => toggleTask(id, true)"
        @snooze="(id, m) => snoozeTask(id, m)"
        @reschedule="(id, d, t) => rescheduleTask(id, d, t)"
        @dismiss="dismissReminder"
      />

      <SettingsDialog v-model:show="state.settingsOpen" />
    </div>
  </NConfigProvider>
</template>

<style scoped>
.app {
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--page);
  color: var(--ink-1);
  overflow: hidden;
}
.main {
  flex: 1;
  display: flex;
  gap: 14px;
  min-height: 0;
  padding: 0 14px 14px;
}
.content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 12px;
  overflow: hidden;
}
.page {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  padding: 20px 22px 14px;
}
h1 {
  margin: 0;
  font-size: 27px;
  line-height: 1.15;
  font-weight: 600;
  letter-spacing: -0.012em;
}
.sub {
  margin: 5px 0 0;
  font-size: 12px;
  color: var(--ink-3);
}
.stamp {
  font-size: 12px;
  color: var(--ink-3);
  letter-spacing: 0.02em;
  padding-bottom: 3px;
}
.qa-wrap {
  padding: 0 22px 8px;
}
.err {
  margin: 0 22px 8px;
  padding: 6px 10px;
  font-size: 12px;
  color: var(--down);
  background: rgba(192, 69, 60, 0.07);
  border-radius: 6px;
}
.listwrap {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 22px 0 22px;
}
.listwrap :deep(.list) {
  padding-bottom: 12px;
}
.skel {
  padding-top: 18px;
}
.skel-row {
  height: 58px;
  display: grid;
  grid-template-columns: 92px minmax(0, 1fr);
  align-items: center;
}
.skel-t {
  height: 10px;
  width: 34px;
  margin-left: 20px;
  border-radius: 3px;
  background: var(--hair-2);
}
.skel-b {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.skel-l1 {
  height: 11px;
  width: 42%;
  border-radius: 3px;
  background: var(--hair-2);
}
.skel-l2 {
  height: 9px;
  width: 24%;
  border-radius: 3px;
  background: var(--hair);
}
</style>
