<script setup lang="ts">
/**
 * 托盘快捷添加小窗的根组件（窗口 label = quick）。
 * 居中弹出，只干一件事：敲一句话、回车/点添加，落库后立刻收起并通知主窗刷新。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch, watchEffect } from 'vue'
import { NConfigProvider, NInput, dateZhCN, zhCN } from 'naive-ui'
import { invoke } from '@tauri-apps/api/core'
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api, isTauri } from '@/api'
import type { Parsed, Settings } from '@/api/types'
import { ACCENTS, buildTheme, type AccentKey } from '@/theme/theme'
import { humanDate, ymd } from '@/lib/date'
import { repeatLabel } from '@/lib/repeat'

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
const text = ref('')
const preview = ref<Parsed | null>(null)
const busy = ref(false)
const error = ref('')
const timingOpen = ref(false)
const manualDate = ref<string | null>(null)
const manualTime = ref<string | null>(null)
const dateText = ref('')
const timeText = ref('')
const timingError = ref('')

const effectiveDate = computed(() => manualDate.value ?? preview.value?.dueDate ?? null)
const effectiveTime = computed(() => manualTime.value ?? preview.value?.dueTime ?? null)
const hasManual = computed(() => !!(manualDate.value || manualTime.value))

function dateChip(s: string | null) {
  if (!s) return ''
  const base = humanDate(s, new Date())
  if (['今天', '明天', '后天'].includes(base)) {
    const d = new Date(`${s}T00:00:00`)
    return `${base} · ${d.getMonth() + 1}月${d.getDate()}日`
  }
  return base
}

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

let parseTimer: number | undefined
let unlisten: UnlistenFn | null = null
let shownAt = Date.now()

watch(text, (v) => {
  window.clearTimeout(parseTimer)
  error.value = ''
  const clean = v.trim()
  if (!clean) {
    preview.value = null
    manualDate.value = null
    manualTime.value = null
    timingOpen.value = false
    timingError.value = ''
    return
  }
  parseTimer = window.setTimeout(async () => {
    try {
      preview.value = await api.parsePreview(clean)
    } catch {
      preview.value = null
    }
  }, 120)
})

function focusInput() {
  void nextTick(() => {
    const el = document.querySelector<HTMLInputElement>('.qadd input')
    if (el) {
      el.focus()
      el.select()
    }
  })
}

async function loadSettings() {
  try {
    const b = await api.bootstrap()
    settings.value = b.settings
  } catch {
    /* 用默认值兜底 */
  }
}

function validDate(v: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(v)) return false
  const [y, m, d] = v.split('-').map(Number)
  const dt = new Date(y, m - 1, d)
  return dt.getFullYear() === y && dt.getMonth() === m - 1 && dt.getDate() === d
}

function validTime(v: string) {
  if (!/^\d{2}:\d{2}$/.test(v)) return false
  const [h, m] = v.split(':').map(Number)
  return h >= 0 && h < 24 && m >= 0 && m < 60
}

function toggleTiming() {
  if (timingOpen.value) {
    timingOpen.value = false
    return
  }
  dateText.value = effectiveDate.value ?? ymd(new Date())
  timeText.value = effectiveTime.value ?? settings.value.defaultClock
  timingError.value = ''
  timingOpen.value = true
  void nextTick(() => document.querySelector<HTMLInputElement>('.tdi')?.focus())
}

/** 编辑器里的值写进覆盖项；格式不对就留在编辑器里，不静默丢 */
function applyTiming(): boolean {
  const d = dateText.value.trim()
  const t = timeText.value.trim()
  if (!validDate(d) || !validTime(t)) {
    timingError.value = '日期用 2026-12-04，时间用 15:00'
    return false
  }
  manualDate.value = d
  manualTime.value = t
  timingError.value = ''
  timingOpen.value = false
  focusInput()
  return true
}

function resetTiming() {
  manualDate.value = null
  manualTime.value = null
  timingOpen.value = false
  timingError.value = ''
}

async function submit() {
  const clean = text.value.trim()
  if (!clean || busy.value) return
  if (timingOpen.value && !applyTiming()) return
  busy.value = true
  error.value = ''
  try {
    const timing = hasManual.value
      ? { dueDate: effectiveDate.value, dueTime: effectiveTime.value }
      : undefined
    await api.addTask(clean, timing)
    if (isTauri) await emit('tasks-changed')
    text.value = ''
    preview.value = null
    resetTiming()
    await close()
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function close() {
  if (isTauri) {
    try {
      await invoke('hide_quick')
    } catch {
      /* 窗口还没建好时忽略 */
    }
  }
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    e.preventDefault()
    if (timingOpen.value) {
      timingOpen.value = false
      focusInput()
      return
    }
    void close()
  }
}

function onBlur() {
  // 刚弹出来那一两百毫秒会先丢一次焦点，别把它当成「点到外面」
  if (Date.now() - shownAt < 350) return
  void close()
}

onMounted(async () => {
  document.documentElement.classList.add('is-quick')
  window.addEventListener('keydown', onKey)
  window.addEventListener('focus', focusInput)
  window.addEventListener('blur', onBlur)

  await loadSettings()
  if (isTauri) {
    unlisten = await listen('quick-open', async () => {
      shownAt = Date.now()
      await loadSettings()
      focusInput()
    })
  } else {
    focusInput()
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  window.removeEventListener('focus', focusInput)
  window.removeEventListener('blur', onBlur)
  window.clearTimeout(parseTimer)
  unlisten?.()
})
</script>

<template>
  <NConfigProvider :theme-overrides="theme.overrides" :locale="uiLocale" :date-locale="dateLocale">
    <div class="wrap">
      <div class="card qadd">
        <div class="hd">
          <span class="ttl">添加任务</span>
          <button class="x" title="关闭（Esc）" @click="close">
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path d="M3 3l6 6M9 3L3 9" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
            </svg>
          </button>
        </div>

        <div class="row">
          <svg class="plus" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M8 3.2v9.6M3.2 8h9.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
          </svg>
          <NInput
            v-model:value="text"
            :bordered="false"
            placeholder="写点什么，回车添加"
            class="input"
            :input-props="{ spellcheck: false }"
            @keydown.enter="submit"
          />
          <button
            class="calbtn"
            :class="{ on: timingOpen, set: hasManual }"
            title="手动指定日期和时间"
            @click="toggleTiming"
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <rect x="2.2" y="3.2" width="11.6" height="10.4" rx="2" fill="none" stroke="currentColor" stroke-width="1.2" />
              <path d="M2.4 6.4h11.2M5.4 1.8v2.6M10.6 1.8v2.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
            </svg>
          </button>
          <button class="addbtn" :disabled="!text.trim() || busy" title="回车也可以" @click="submit">添加</button>
        </div>

        <div v-if="timingOpen" class="tedit" :title="timingError">
          <span class="tlab">日期</span>
          <input
            v-model="dateText"
            class="tdi"
            :class="{ bad: !!timingError }"
            placeholder="2026-12-04"
            maxlength="10"
            spellcheck="false"
            @input="timingError = ''"
            @keydown.enter.prevent="applyTiming"
          />
          <span class="tlab">时间</span>
          <input
            v-model="timeText"
            class="tti"
            :class="{ bad: !!timingError }"
            placeholder="15:00"
            maxlength="5"
            spellcheck="false"
            @input="timingError = ''"
            @keydown.enter.prevent="applyTiming"
          />
          <button class="tok" :class="{ bad: !!timingError }" :title="timingError" @click="applyTiming">
            {{ timingError ? '格式不对' : '确定' }}
          </button>
          <button v-if="hasManual" class="treset" @click="resetTiming">跟随文字</button>
        </div>

        <div v-else class="preview">
          <template v-if="preview && text.trim()">
            <span class="chip-title">{{ preview.title || '（无标题）' }}</span>
            <button
              v-if="effectiveDate"
              class="chip"
              :class="{ manual: !!manualDate }"
              title="点这里手动改日期"
              @click="toggleTiming"
            >
              {{ dateChip(effectiveDate) }}
            </button>
            <button
              v-if="effectiveTime"
              class="chip num"
              :class="{ manual: !!manualTime }"
              title="点这里手动改时间"
              @click="toggleTiming"
            >
              {{ effectiveTime }}<i v-if="preview.defaulted && !manualTime" class="dft">默认</i>
            </button>
            <span v-if="preview.repeatRule" class="chip soft">{{ repeatLabel(preview.repeatRule) }}</span>
            <span v-if="preview.priority > 0" class="chip pri">{{ '!'.repeat(preview.priority) }}</span>
          </template>
          <span v-else class="ph">回车添加 · Esc 关闭</span>
          <span v-if="error" class="err">{{ error }}</span>
        </div>
      </div>
    </div>
  </NConfigProvider>
</template>

<style scoped>
.wrap {
  padding: 12px;
}
.card {
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--r-panel);
  box-shadow: var(--shadow-float);
  padding: 11px 13px 10px;
}
.hd {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 18px;
}
.ttl {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-1);
  letter-spacing: 0.01em;
}
.x {
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
}
.x:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.x svg {
  width: 11px;
  height: 11px;
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 38px;
  margin-top: 7px;
  padding: 0 5px 0 9px;
  border: 1px solid var(--border);
  border-radius: 8px;
  background: var(--panel-2);
  transition: box-shadow 0.15s, border-color 0.15s, background 0.15s;
}
.row:focus-within {
  background: var(--bg);
  border-color: transparent;
  box-shadow: 0 0 0 1px var(--accent), 0 0 0 4px var(--accent-soft);
}
.plus {
  width: 15px;
  height: 15px;
  flex: 0 0 15px;
  color: var(--ink-3);
}
.row:focus-within .plus {
  color: var(--accent);
}
.input {
  flex: 1 1 0;
  min-width: 0;
  --n-height: 36px !important;
}
.calbtn {
  width: 26px;
  height: 26px;
  flex: 0 0 26px;
  padding: 0;
  border: 0;
  border-radius: var(--r-control);
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
}
.calbtn:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.calbtn.on {
  background: var(--accent-soft);
  color: var(--accent);
}
.calbtn.set {
  color: var(--accent);
}
.calbtn svg {
  width: 15px;
  height: 15px;
}
.addbtn {
  flex: 0 0 auto;
  height: 28px;
  padding: 0 13px;
  border: 0;
  border-radius: 6px;
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 12.5px;
  font-weight: 500;
  cursor: default;
  transition: background 0.15s, color 0.15s;
}
.addbtn:hover:not(:disabled) {
  background: var(--accent-hover);
}
.addbtn:disabled {
  background: var(--panel-2);
  color: var(--ink-2);
}
.preview {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 22px;
  margin-top: 5px;
  padding-left: 3px;
  overflow: hidden;
  white-space: nowrap;
}
.tedit {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 22px;
  margin-top: 5px;
  padding-left: 3px;
}
.tdi,
.tti {
  height: 22px;
  border: 1px solid var(--hair-2);
  border-radius: 4px;
  background: var(--panel-2);
  color: var(--ink-1);
  font-family: var(--font-num);
  font-size: 11px;
  padding: 0 5px;
  outline: none;
}
.tlab {
  font-size: 10px;
  color: var(--ink-3);
  white-space: nowrap;
}
.tdi {
  width: 92px;
}
.tti {
  width: 50px;
}
.tdi:focus,
.tti:focus {
  border-color: var(--accent);
  background: var(--bg);
  box-shadow: 0 0 0 2px var(--accent-soft);
}
.tdi.bad,
.tti.bad {
  border-color: var(--down);
}
.tok {
  height: 22px;
  padding: 0 8px;
  border: 0;
  border-radius: 4px;
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 11px;
  cursor: default;
}
.tok:hover {
  background: var(--accent-hover);
}
.tok.bad {
  background: var(--down);
  color: #fff;
}
.treset {
  height: 22px;
  padding: 0 4px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-3);
  font-size: 11px;
  cursor: default;
}
.treset:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.ph {
  font-size: 11.5px;
  color: var(--ink-3);
}
.err {
  font-size: 11.5px;
  color: var(--down);
  overflow: hidden;
  text-overflow: ellipsis;
}
.chip-title {
  font-size: 12px;
  color: var(--ink-2);
  max-width: 140px;
  overflow: hidden;
  text-overflow: ellipsis;
}
.chip {
  font-size: 11px;
  color: var(--ink-2);
  background: var(--panel-2);
  border: 1px solid var(--hair-2);
  border-radius: 4px;
  padding: 0 6px;
  line-height: 18px;
  flex: 0 0 auto;
  font-family: inherit;
}
.chip:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.chip.manual {
  color: var(--accent);
  background: var(--accent-soft);
  border-color: transparent;
}
.chip.soft {
  color: var(--ink-3);
}
.chip .dft {
  font-style: normal;
  font-size: 10px;
  color: var(--ink-3);
  margin-left: 3px;
}
.chip.pri {
  color: var(--warn);
  border-color: rgba(183, 122, 22, 0.3);
}
</style>
