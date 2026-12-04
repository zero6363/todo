<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { NDatePicker, NInput, NTimePicker } from 'naive-ui'
import { api } from '@/api'
import type { Parsed } from '@/api/types'
import { addTask, state } from '@/stores/app'
import { humanDate } from '@/lib/date'
import { repeatLabel } from '@/lib/repeat'

const text = ref('')
const preview = ref<Parsed | null>(null)
const busy = ref(false)
const timingOpen = ref(false)
const manualDate = ref<string | null>(null)
const manualTime = ref<string | null>(null)
let timer: number | undefined

const effectiveDate = computed(() => manualDate.value ?? preview.value?.dueDate ?? null)
const effectiveTime = computed(() => manualTime.value ?? preview.value?.dueTime ?? null)
const hasManual = computed(() => !!(manualDate.value || manualTime.value))
const targetListId = computed(() => (state.filter.kind === 'list' ? state.filter.listId ?? null : null))
const targetListName = computed(
  () => state.lists.find((l) => l.id === targetListId.value)?.name ?? ''
)
const placeholder = computed(() => {
  if (state.filter.kind === 'done') return '写一条，新任务会加到「全部」'
  return targetListName.value ? `在「${targetListName.value}」里添加，回车落库` : '写点什么，例如 明天 评审'
})

watch(text, (v) => {
  window.clearTimeout(timer)
  const clean = v.trim()
  if (!clean) {
    preview.value = null
    manualDate.value = null
    manualTime.value = null
    timingOpen.value = false
    return
  }
  timer = window.setTimeout(async () => {
    try {
      preview.value = await api.parsePreview(clean)
    } catch {
      preview.value = null
    }
  }, 120)
})

function resetTiming() {
  manualDate.value = null
  manualTime.value = null
  timingOpen.value = false
}

function dateChip(s: string | null) {
  if (!s) return ''
  const base = humanDate(s, new Date(state.nowTs))
  if (['今天', '明天', '后天'].includes(base)) {
    const d = new Date(`${s}T00:00:00`)
    return `${base} · ${d.getMonth() + 1}月${d.getDate()}日`
  }
  return base
}

function onEsc(e: KeyboardEvent) {
  if (!timingOpen.value) return
  e.stopPropagation()
  timingOpen.value = false
}

function focusInput() {
  void nextTick(() => {
    document.querySelector<HTMLInputElement>('.qa input')?.focus()
  })
}

function closeTiming() {
  timingOpen.value = false
}

defineExpose({ focus: focusInput, closeTiming })

async function submit() {
  const clean = text.value.trim()
  if (!clean || busy.value) return
  busy.value = true
  try {
    const timing = hasManual.value
      ? { dueDate: effectiveDate.value, dueTime: effectiveTime.value }
      : undefined
    const fromDone = state.filter.kind === 'done'
    await addTask(clean, timing, targetListId.value)
    text.value = ''
    preview.value = null
    resetTiming()
    // 已完成页保留快速添加；提交后切回全部，让新任务立刻可见。
    if (fromDone && state.filter.kind === 'done') state.filter = { kind: 'all' }
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="qa" :class="{ filled: !!text.trim() }" @keydown.esc="onEsc">
    <div class="row">
      <svg class="plus" viewBox="0 0 16 16" aria-hidden="true">
        <path d="M8 3.2v9.6M3.2 8h9.6" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" />
      </svg>
      <NInput
        v-model:value="text"
        :bordered="false"
        :placeholder="placeholder"
        class="input"
        :input-props="{ spellcheck: false }"
        @keydown.enter="submit"
      />
      <button
        class="timingbtn"
        :class="{ on: timingOpen, set: hasManual }"
        title="手动指定日期和时间"
        @click="timingOpen = !timingOpen"
      >
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <rect x="2.2" y="3.2" width="11.6" height="10.4" rx="2" fill="none" stroke="currentColor" stroke-width="1.2" />
          <path d="M2.4 6.4h11.2M5.4 1.8v2.6M10.6 1.8v2.6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
        </svg>
      </button>
      <button class="addbtn" :disabled="!text.trim() || busy" title="回车也可以" @click="submit">添加</button>
    </div>

    <div v-if="timingOpen" class="timing">
      <NDatePicker
        :formatted-value="effectiveDate as any"
        value-format="yyyy-MM-dd"
        type="date"
        size="small"
        :clearable="false"
        placeholder="日期"
        class="tdate"
        @update:formatted-value="(v: any) => (manualDate = v)"
      />
      <NTimePicker
        :formatted-value="effectiveTime as any"
        format="HH:mm"
        value-format="HH:mm"
        size="small"
        :clearable="false"
        placeholder="时间"
        class="ttime"
        @update:formatted-value="(v: any) => (manualTime = v)"
      />
      <button v-if="hasManual" class="reset" @click="resetTiming">跟随文字</button>
      <span v-else class="thint">优先于文字</span>
    </div>

    <div v-if="preview && text.trim()" class="chips">
      <span class="chip-title">{{ preview.title || '（无标题）' }}</span>
      <button
        v-if="effectiveDate"
        class="chip manualable"
        :class="{ manual: !!manualDate }"
        title="点这里手动改日期"
        @click="timingOpen = true"
      >
        {{ dateChip(effectiveDate) }}
      </button>
      <button
        v-if="effectiveTime"
        class="chip num manualable"
        :class="{ manual: !!manualTime }"
        title="点这里手动改时间"
        @click="timingOpen = true"
      >
        {{ effectiveTime }}<i v-if="preview.defaulted && !manualTime" class="dft">默认</i>
      </button>
      <span v-if="preview.repeatRule" class="chip soft">{{ repeatLabel(preview.repeatRule) }}</span>
      <span v-if="preview.priority > 0" class="chip pri" :data-p="preview.priority">
        {{ '!'.repeat(preview.priority) }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.qa {
  border: 1px solid var(--border);
  background: var(--panel-2);
  border-radius: var(--r-panel);
  padding: 6px 10px 5px 12px;
  transition: box-shadow 0.15s, border-color 0.15s, background 0.15s;
}
.qa:focus-within {
  background: var(--bg);
  border-color: transparent;
  box-shadow: 0 0 0 1px var(--accent), 0 0 0 4px var(--accent-soft);
}
.row {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 36px;
  position: relative;
}
.plus {
  width: 15px;
  height: 15px;
  color: var(--ink-3);
  flex: 0 0 15px;
}
.qa:focus-within .plus {
  color: var(--accent);
}
.input {
  flex: 1;
  --n-height: 36px !important;
}
.input :deep(.n-input__input-el) {
  padding-right: 6px;
}
.timingbtn {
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
.timingbtn:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.timingbtn.on {
  background: var(--accent-soft);
  color: var(--accent);
}
.timingbtn.set {
  color: var(--accent);
}
.timingbtn svg {
  width: 15px;
  height: 15px;
}
.timing {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 2px 2px 7px 23px;
}
.tdate {
  width: 136px;
}
.ttime {
  width: 98px;
}
.reset {
  height: 26px;
  padding: 0 6px;
  border: 0;
  border-radius: var(--r-control);
  background: transparent;
  color: var(--ink-3);
  font-size: 11.5px;
  cursor: default;
}
.reset:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.thint {
  font-size: 11.5px;
  color: var(--ink-3);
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
.chips {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px;
  padding: 1px 2px 7px 23px;
}
.chip-title {
  font-size: 12.5px;
  color: var(--ink-2);
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chip {
  font-size: 11.5px;
  color: var(--ink-2);
  background: var(--bg);
  border: 1px solid var(--hair-2);
  border-radius: 4px;
  padding: 0 6px;
  line-height: 18px;
  flex: 0 0 auto;
  font-family: inherit;
}
.chip.manualable {
  cursor: default;
}
.chip.manualable:hover {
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
  font-size: 10.5px;
  color: var(--ink-3);
  margin-left: 4px;
}
.chip.pri[data-p='1'] {
  color: var(--info);
  border-color: rgba(44, 122, 140, 0.28);
}
.chip.pri[data-p='2'] {
  color: var(--warn);
  border-color: rgba(183, 122, 22, 0.3);
}
.chip.pri[data-p='3'] {
  color: var(--down);
  border-color: rgba(192, 69, 60, 0.3);
}
</style>
