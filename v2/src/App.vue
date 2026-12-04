<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch, watchEffect } from 'vue'
import { NConfigProvider, NInput, dateZhCN, zhCN } from 'naive-ui'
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
  dismissUndo,
  dismissUndoDelete,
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
  undoComplete,
  undoDeleteTask,
  visibleTasks
} from '@/stores/app'
import { ymd } from '@/lib/date'
import { effectiveAt } from '@/lib/taskTime'
import { installWindowSizeMemory } from '@/lib/windowSize'

// Naive 默认的日期面板把「now」叫“此刻”；待办里的语义应该是“今天”。
// 注意 now 在通用 locale 的 DatePicker 分组里，dateLocale 只负责月/周格式。
const uiLocale = { ...zhCN, DatePicker: { ...zhCN.DatePicker, now: '今天' } }
const dateLocale = dateZhCN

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
const searching = computed(() => !!state.searchQuery.trim())
// 首屏数据还没回来时先铺骨架，避免侧栏/页头/概览先亮出“0 条”的假空态。
const booting = computed(() => state.loading && state.tasks.length === 0)

const subtitle = computed(() => {
  const list = visibleTasks.value
  if (searching.value) {
    return state.searchAll
      ? `全部任务找到 ${list.length} 条`
      : `当前视图找到 ${list.length} 条`
  }
  if (state.filter.kind === 'done') return `${list.length} 条已完成`
  const late = list.filter((t) => {
    const at = effectiveAt(t)
    return at !== null && at < state.nowTs
  }).length
  const base = late > 0 ? `${list.length} 项未完成 · ${late} 项已逾期` : `${list.length} 项未完成`
  if (state.filter.kind === 'today' && counts.value.undated > 0) {
    return `${base} · 含未排时间 ${counts.value.undated} 项`
  }
  return base
})

// 搜索时详情跟着结果走，避免左边只剩两条、右边还停在一条看不见的任务上
watch(
  () => state.searchQuery,
  () => {
    if (!searching.value) {
      // 清空关键词后「全部」范围不再有意义，避免下次搜索意外跨清单。
      if (state.searchAll) state.searchAll = false
      return
    }
    const list = visibleTasks.value
    if (!list.some((t) => t.id === state.selectedId)) state.selectedId = list[0]?.id ?? null
  }
)

const stamp = computed(() => {
  const d = now.value
  const w = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'][d.getDay()]
  return `${String(d.getMonth() + 1).padStart(2, '0')}.${String(d.getDate()).padStart(2, '0')} ${w}`
})

let unlisten: (() => void) | null = null
let unlistenChanged: UnlistenFn | null = null
let unlistenSettings: UnlistenFn | null = null
let disposeWindowSize: (() => void) | null = null
let trayHintTimer: number | undefined
const quickAdd = ref<{ focus: () => void; closeTiming: () => void } | null>(null)
const trayHint = ref(false)
const helpOpen = ref(false)

const TRAY_HINT_KEY = 'lighttodo.trayHintSeen.v1'

function dismissTrayHint() {
  trayHint.value = false
  if (trayHintTimer) window.clearTimeout(trayHintTimer)
  trayHintTimer = undefined
}

function maybeShowTrayHint() {
  if (!isTauri) return
  try {
    if (localStorage.getItem(TRAY_HINT_KEY)) return
    localStorage.setItem(TRAY_HINT_KEY, '1')
    trayHint.value = true
    trayHintTimer = window.setTimeout(() => {
      trayHint.value = false
      trayHintTimer = undefined
    }, 12000)
  } catch {
    /* 隐私模式写不了 localStorage 时就不提示 */
  }
}

watch(
  () => state.filter,
  () => {
    // 换视图时把「搜索全部」收回，避免下次搜索意外跨清单
    if (state.searchAll) state.searchAll = false
  }
)

watch(
  () => state.settingsOpen,
  (open) => {
    if (open) quickAdd.value?.closeTiming()
  }
)

function focusAdd() {
  if (state.filter.kind === 'done') state.filter = { kind: 'all' }
  quickAdd.value?.focus()
}

function focusSearch() {
  document.querySelector<HTMLInputElement>('.page .search input')?.focus()
}

function selectFirstMatch() {
  const first = visibleTasks.value[0]
  if (first) select(first.id)
}

function clearSearch(e: KeyboardEvent) {
  e.stopPropagation()
  state.searchQuery = ''
}

function isTyping(el: EventTarget | null) {
  const t = el as HTMLElement | null
  return !!t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)
}

function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
    e.preventDefault()
    focusSearch()
    return
  }
  if (e.key === 'Escape') {
    if (helpOpen.value) {
      helpOpen.value = false
      return
    }
    if (state.settingsOpen) {
      state.settingsOpen = false
      return
    }
    const el = e.target as HTMLElement | null
    // 正在编辑标题/备注/一句话改时间时，Esc 只交还给输入框，不关闭详情。
    if (isTyping(el)) {
      if (el?.tagName === 'INPUT' && el.closest('.search')) state.searchQuery = ''
      return
    }
    // 下拉、日期面板、删除确认等浮层打开时，先让浮层自己处理，不越过它关详情。
    if (document.querySelector('.n-popover, .n-base-select-menu')) return
    if (state.searchQuery) {
      state.searchQuery = ''
      return
    }
    select(null)
    return
  }
  if (
    !state.settingsOpen &&
    !isTyping(e.target) &&
    !e.ctrlKey &&
    !e.metaKey &&
    !e.altKey &&
    e.key === '?'
  ) {
    e.preventDefault()
    helpOpen.value = true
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
  disposeWindowSize = await installWindowSizeMemory()
  startClock()
  await load()
  maybeShowTrayHint()

  if (isTauri) {
    // 提醒卡片住在独立的置顶小窗里；主窗口只负责列表，收到变更就刷新
    unlistenChanged = await listen('tasks-changed', () => {
      void load()
    })
    unlistenSettings = await listen('open-settings', () => {
      state.settingsOpen = true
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
  disposeWindowSize?.()
  if (trayHintTimer) window.clearTimeout(trayHintTimer)
  unlisten?.()
  unlistenChanged?.()
  unlistenSettings?.()
})

const todayTip = computed(
  () =>
    `今天 ${counts.value.today} 件（含未排时间 ${counts.value.undated} 件） · ${ymd(now.value)}`
)
</script>

<template>
  <NConfigProvider :theme-overrides="theme.overrides" :locale="uiLocale" :date-locale="dateLocale">
    <div class="app">
      <TitleBar />

      <div v-if="booting" class="boot" aria-busy="true" aria-label="正在载入任务">
        <div class="boot-rail">
          <div class="boot-line w60" />
          <div class="boot-line w92" />
          <div class="boot-line w72" />
          <div class="boot-line w88" />
          <div class="boot-line w64" />
        </div>
        <div class="boot-content">
          <div class="boot-head">
            <div class="boot-line w24 tall" />
            <div class="boot-line w34" />
          </div>
          <div class="boot-card" />
          <div class="boot-line w46" />
          <div class="boot-line w94" />
          <div class="boot-line w86" />
          <div class="boot-line w90" />
          <div class="boot-line w78" />
        </div>
        <div class="boot-detail">
          <div class="boot-line w42 tall" />
          <div class="boot-line w32" />
          <div class="boot-card small" />
          <div class="boot-card small" />
        </div>
      </div>

      <div v-else class="main">
        <SideRail @settings="state.settingsOpen = true" @help="helpOpen = true" />

        <section class="content">
          <header class="page">
            <div class="pt">
              <h1 :title="currentTitle">{{ currentTitle }}</h1>
              <p class="sub">{{ subtitle }}</p>
            </div>
            <div class="tools">
              <NInput
                v-model:value="state.searchQuery"
                class="search"
                size="small"
                clearable
                :placeholder="searching ? (state.searchAll ? '搜索全部任务…' : '搜索当前视图…') : '搜索任务'"
                :title="state.searchAll ? '搜索全部清单和状态（Ctrl+F）' : '只在当前视图里搜索；点右侧「全部」可跨清单（Ctrl+F）'"
                @keydown.enter="selectFirstMatch"
                @keydown.esc.stop="clearSearch"
              >
                <template #prefix>
                  <svg class="search-ico" viewBox="0 0 16 16" aria-hidden="true">
                    <circle cx="7" cy="7" r="4.3" fill="none" stroke="currentColor" stroke-width="1.2" />
                    <path d="M10.2 10.2L13.6 13.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
                  </svg>
                </template>
              </NInput>
              <button
                class="scope"
                :class="{ on: state.searchAll }"
                :title="state.searchAll ? '正在搜索全部任务' : '只搜当前视图，点一下搜全部'"
                @click="state.searchAll = !state.searchAll; selectFirstMatch()"
              >
                {{ state.searchAll ? '全部' : '当前' }}
              </button>
              <div class="stamp num" :title="todayTip">{{ stamp }}</div>
            </div>
          </header>

          <div class="qa-wrap">
            <QuickAdd ref="quickAdd" />
          </div>

          <div v-if="state.error" class="err">
            <span class="err-text">{{ state.error }}</span>
            <button class="err-retry" @click="load()">重试</button>
          </div>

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
              :kind="searching && state.searchAll ? 'all' : state.filter.kind"
              :now-ts="state.nowTs"
              :selected-id="state.selectedId"
              @select="select($event)"
              @toggle="(id, done) => toggleTask(id, done)"
            >
              <template #empty>
                <EmptyState
                  :kind="state.filter.kind"
                  :query="state.searchQuery"
                  :done-count="
                    state.filter.kind === 'list' && state.filter.listId
                      ? counts.doneByList[state.filter.listId] ?? 0
                      : 0
                  "
                  @add="focusAdd"
                />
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

      <div v-if="trayHint" class="tray-tip" role="status">
        <span class="tray-ico" aria-hidden="true">▣</span>
        <span class="tray-start"><b>关闭窗口不会退出</b>，轻待办会收进托盘继续提醒。</span>
        <button class="tray-ok" @click="dismissTrayHint">知道了</button>
      </div>

      <div v-if="state.undo" class="undo-toast" role="status">
        <span class="undo-text">已完成「{{ state.undo.title }}」</span>
        <button class="undo-btn" @click="undoComplete">撤销</button>
        <button class="undo-x" title="关闭提示" @click="dismissUndo">×</button>
      </div>

      <div v-if="state.undoDelete" class="undo-toast delete" role="status">
        <span class="undo-text">已删除「{{ state.undoDelete.title }}」</span>
        <button class="undo-btn" @click="undoDeleteTask">撤销</button>
        <button class="undo-x" title="关闭提示" @click="dismissUndoDelete">×</button>
      </div>

      <div v-if="helpOpen" class="help-mask" @click.self="helpOpen = false">
        <div class="help-card" role="dialog" aria-label="快捷键">
          <div class="help-hd">
            <b>快捷键</b>
            <button class="undo-x" title="关闭（Esc）" @click="helpOpen = false">×</button>
          </div>
          <dl>
            <dt><kbd>N</kbd></dt><dd>聚焦快速添加</dd>
            <dt><kbd>Ctrl</kbd> + <kbd>F</kbd></dt><dd>搜索</dd>
            <dt><kbd>Esc</kbd></dt><dd>按层级关闭浮层 / 详情 / 搜索</dd>
            <dt><kbd>?</kbd></dt><dd>打开这份帮助</dd>
          </dl>
          <p class="help-tip">任务详情里的标题、备注和其他字段都会自动保存，不需要手动保存。</p>
          <p class="help-tip">搜索框右侧「当前 / 全部」可以切换搜索范围。</p>
        </div>
      </div>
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
.boot {
  flex: 1;
  display: flex;
  gap: 14px;
  min-height: 0;
  padding: 0 14px 14px;
}
.boot-rail {
  width: 236px;
  flex: 0 0 236px;
  display: flex;
  flex-direction: column;
  gap: 14px;
  padding: 10px 10px 0;
}
.boot-content {
  flex: 1;
  min-width: 0;
  padding: 24px 22px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 12px;
}
.boot-detail {
  width: 364px;
  flex: 0 0 364px;
  padding: 18px;
  background: var(--panel-2);
  border: 1px solid var(--border);
  border-radius: 10px;
}
.boot-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 20px;
  margin-bottom: 18px;
}
.boot-line {
  height: 10px;
  margin-bottom: 14px;
  border-radius: 4px;
  background: var(--hair);
  animation: boot-pulse 1.2s ease-in-out infinite;
}
.boot-line.tall {
  height: 18px;
  margin-bottom: 10px;
}
.boot-line.w24 { width: 24%; }
.boot-line.w32 { width: 32%; }
.boot-line.w34 { width: 34%; }
.boot-line.w42 { width: 42%; }
.boot-line.w46 { width: 46%; }
.boot-line.w60 { width: 60%; }
.boot-line.w64 { width: 64%; }
.boot-line.w72 { width: 72%; }
.boot-line.w78 { width: 78%; }
.boot-line.w86 { width: 86%; }
.boot-line.w88 { width: 88%; }
.boot-line.w90 { width: 90%; }
.boot-line.w92 { width: 92%; }
.boot-line.w94 { width: 94%; }
.boot-card {
  height: 92px;
  margin: 2px 0 20px;
  border: 1px solid var(--hair);
  border-radius: 8px;
  background: var(--panel-2);
  animation: boot-pulse 1.2s ease-in-out infinite;
}
.boot-card.small {
  height: 64px;
  margin-top: 18px;
}
@keyframes boot-pulse {
  0%, 100% { opacity: 0.45; }
  50% { opacity: 0.9; }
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
  gap: 16px;
  padding: 20px 22px 14px;
}
.pt {
  flex: 1 1 auto;
  min-width: 0;
}
h1 {
  margin: 0;
  font-size: 27px;
  line-height: 1.15;
  font-weight: 600;
  letter-spacing: -0.012em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sub {
  margin: 5px 0 0;
  font-size: 12px;
  color: var(--ink-3);
}
.tools {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: 0 0 auto;
}
.search {
  width: 190px;
  --n-height: 30px !important;
}
.scope {
  flex: 0 0 auto;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--hair-2);
  border-radius: 5px;
  background: var(--bg);
  color: var(--ink-3);
  font-size: 11px;
  cursor: default;
}
.scope:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.scope.on {
  background: var(--accent-soft);
  border-color: transparent;
  color: var(--accent);
}
.search-ico {
  width: 14px;
  height: 14px;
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
  display: flex;
  align-items: center;
  gap: 8px;
}
.err-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.err-retry {
  flex: 0 0 auto;
  height: 22px;
  padding: 0 8px;
  border: 1px solid rgba(192, 69, 60, 0.3);
  border-radius: 4px;
  background: transparent;
  color: var(--down);
  font-size: 11px;
  cursor: default;
}
.err-retry:hover {
  background: var(--down);
  color: #fff;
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
  height: 52px;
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

.undo-toast {
  position: fixed;
  left: 50%;
  bottom: 18px;
  z-index: 70;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: min(460px, calc(100vw - 40px));
  padding: 8px 10px 8px 12px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  box-shadow: var(--shadow-float);
  color: var(--ink-1);
  font-size: 12px;
}
.undo-toast.delete {
  bottom: 64px;
}
.undo-text {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.undo-btn {
  flex: 0 0 auto;
  height: 24px;
  padding: 0 9px;
  border: 0;
  border-radius: 5px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 12px;
  cursor: default;
}
.undo-btn:hover {
  background: var(--accent);
  color: var(--accent-ink);
}
.undo-x {
  flex: 0 0 auto;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-3);
  font-size: 15px;
  line-height: 1;
  cursor: default;
}
.undo-x:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.tray-tip {
  position: fixed;
  left: 18px;
  bottom: 64px;
  z-index: 70;
  display: flex;
  align-items: center;
  gap: 8px;
  max-width: min(430px, calc(100vw - 36px));
  padding: 8px 9px 8px 11px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--bg);
  box-shadow: var(--shadow-float);
  color: var(--ink-2);
  font-size: 12px;
  line-height: 1.4;
}
.tray-ico {
  flex: 0 0 auto;
  color: var(--accent);
  font-size: 14px;
}
.tray-start {
  min-width: 0;
}
.tray-start b {
  color: var(--ink-1);
  font-weight: 600;
}
.tray-ok {
  flex: 0 0 auto;
  height: 24px;
  padding: 0 8px;
  border: 0;
  border-radius: 5px;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 12px;
  cursor: default;
}
.tray-ok:hover {
  background: var(--accent);
  color: var(--accent-ink);
}

.help-mask {
  position: fixed;
  inset: 0;
  z-index: 80;
  display: grid;
  place-items: center;
  background: rgba(20, 26, 34, 0.18);
}
.help-card {
  width: min(420px, calc(100vw - 40px));
  padding: 16px 18px 14px;
  border: 1px solid var(--border);
  border-radius: 10px;
  background: var(--bg);
  box-shadow: var(--shadow-float);
  color: var(--ink-1);
}
.help-hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
  font-size: 13px;
}
.help-card dl {
  display: grid;
  grid-template-columns: 118px 1fr;
  gap: 8px 12px;
  margin: 0;
  font-size: 12px;
}
.help-card dt {
  color: var(--ink-2);
  text-align: right;
}
.help-card dd {
  margin: 0;
  color: var(--ink-3);
}
.help-card kbd {
  padding: 1px 5px;
  border: 1px solid var(--hair-2);
  border-bottom-width: 2px;
  border-radius: 4px;
  background: var(--panel-2);
  color: var(--ink-1);
  font-family: var(--font-num);
  font-size: 10.5px;
}
.help-tip {
  margin: 14px 0 0;
  padding-top: 10px;
  border-top: 1px solid var(--hair);
  color: var(--ink-3);
  font-size: 11.5px;
}
.help-tip + .help-tip {
  margin-top: 6px;
  padding-top: 0;
  border-top: 0;
}

@media (max-width: 1120px) {
  .page {
    gap: 10px;
    padding: 18px 18px 12px;
  }
  h1 {
    font-size: 25px;
  }
  .search {
    width: 150px;
  }
  .stamp {
    font-size: 11px;
  }
}

@media (max-width: 1080px) {
  .stamp {
    display: none;
  }
}
</style>
