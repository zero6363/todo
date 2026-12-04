<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { NButton, NDatePicker, NInput, NInputNumber, NPopconfirm, NSelect, NSwitch, NTimePicker } from 'naive-ui'
import { api } from '@/api'
import type { Parsed, Task, TaskPatch } from '@/api/types'
import DetailOverview from '@/components/DetailOverview.vue'
import { removeTask, state, toggleTask, updateTask } from '@/stores/app'
import { addDays, hm, humanDate, parseStamp, ymd } from '@/lib/date'
import { isSnoozed } from '@/lib/taskTime'
import { baseRule as repeatBase, isDoneBased, repeatOptions } from '@/lib/repeat'

const props = defineProps<{ task: Task | null; nowTs: number }>()
defineEmits<{
  (e: 'close'): void
  (e: 'select', id: number): void
  (e: 'add'): void
}>()

const title = ref('')
const notes = ref('')
const lastId = ref<number | null>(null)
const editId = ref<number | null>(null)
const savedTitle = ref('')
const savedNotes = ref('')
const savedFlash = ref(false)
let flashTimer: number | undefined
let titleTimer: number | undefined
let notesTimer: number | undefined

const naturalText = ref('')
const naturalPreview = ref<Parsed | null>(null)
const naturalPreviewFor = ref('')
const naturalBusy = ref(false)
const naturalError = ref('')
let naturalTimer: number | undefined
let naturalSeq = 0

const commonTimes = ['08:00', '09:00', '12:00', '14:00', '18:00', '20:00']

function resetNatural() {
  window.clearTimeout(naturalTimer)
  naturalSeq++
  naturalText.value = ''
  naturalPreview.value = null
  naturalPreviewFor.value = ''
  naturalBusy.value = false
  naturalError.value = ''
}

function clearDraftTimers() {
  window.clearTimeout(titleTimer)
  window.clearTimeout(notesTimer)
  titleTimer = undefined
  notesTimer = undefined
}

function loadFrom(t: Task) {
  clearDraftTimers()
  editId.value = t.id
  title.value = t.title
  notes.value = t.notes
  savedTitle.value = t.title
  savedNotes.value = t.notes
  resetNatural()
}

/** 把还没提交的标题/备注写回去（切任务、关闭详情时用） */
function flush(id: number | null = editId.value) {
  if (!id) return
  window.clearTimeout(titleTimer)
  window.clearTimeout(notesTimer)
  titleTimer = undefined
  notesTimer = undefined
  const v = title.value.trim()
  if (!v) {
    title.value = savedTitle.value
  } else if (v !== savedTitle.value) {
    savedTitle.value = v
    void updateTask({ id, title: v })
  }
  if (notes.value !== savedNotes.value) {
    savedNotes.value = notes.value
    void updateTask({ id, notes: notes.value })
  }
}

watch(
  () => props.task,
  (t, old) => {
    // 换任务前先把上一条的编辑落下，避免输入框里的内容跟着丢
    if (old && old.id !== t?.id) flush(old.id)
    if (!t) {
      editId.value = null
      return
    }
    if (t.id !== lastId.value) {
      lastId.value = t.id
      loadFrom(t)
    }
  },
  { immediate: true }
)

const task = computed(() => props.task)
const completed = computed(() => !!task.value?.completed)
const today = computed(() => ymd(new Date(props.nowTs)))

// 标题和备注也走自动保存：输入停顿后落库，失焦/切任务/关闭详情时立即落库。
watch(title, (v) => {
  if (v === savedTitle.value) return
  window.clearTimeout(titleTimer)
  titleTimer = window.setTimeout(() => commitTitle(), 600)
})
watch(notes, (v) => {
  if (v === savedNotes.value) return
  window.clearTimeout(notesTimer)
  notesTimer = window.setTimeout(() => commitNotes(), 600)
})

watch(naturalText, (v) => {
  window.clearTimeout(naturalTimer)
  naturalError.value = ''
  const clean = v.trim()
  if (!clean) {
    naturalSeq++
    naturalPreview.value = null
    naturalPreviewFor.value = ''
    naturalBusy.value = false
    return
  }
  naturalTimer = window.setTimeout(() => void parseNatural(clean), 180)
})

async function parseNatural(clean: string) {
  const seq = ++naturalSeq
  naturalBusy.value = true
  naturalError.value = ''
  try {
    const p = await api.parseSchedule(clean)
    if (seq !== naturalSeq) return
    naturalPreview.value = p
    naturalPreviewFor.value = clean
    if (!p.dueDate && !p.dueTime) naturalError.value = '没识别到日期或时间'
  } catch {
    if (seq !== naturalSeq) return
    naturalPreview.value = null
    naturalPreviewFor.value = ''
    naturalError.value = '识别失败，请再试一次'
  } finally {
    if (seq === naturalSeq) naturalBusy.value = false
  }
}

async function applyNatural() {
  const clean = naturalText.value.trim()
  if (!clean || !task.value) return
  window.clearTimeout(naturalTimer)
  let p = naturalPreview.value
  if (!p || naturalPreviewFor.value !== clean) {
    await parseNatural(clean)
    p = naturalPreview.value
  }
  if (!p || (!p.dueDate && !p.dueTime)) {
    naturalError.value = '没识别到日期或时间'
    return
  }
  const next: TaskPatch = { id: task.value.id }
  if (p.dueDate) next.dueDate = p.dueDate
  if (p.dueTime) next.dueTime = p.dueTime
  patch(next)
  naturalText.value = ''
}

/** 「下周一」按下一个自然周算，即使今天就是周一，也落在一周后 */
const nextMonday = computed(() => {
  const base = new Date(`${today.value}T00:00:00`)
  const delta = ((1 - base.getDay() + 7) % 7) || 7
  return addDays(today.value, delta)
})

const nextMonthFirst = computed(() => {
  const d = new Date(`${today.value}T00:00:00`)
  return ymd(new Date(d.getFullYear(), d.getMonth() + 1, 1))
})

const naturalHint = computed(() => {
  if (naturalError.value) return naturalError.value
  if (naturalBusy.value) return '识别中…'
  const p = naturalPreview.value
  if (!p) return '例如：明天8点、下周一 14:00'
  if (!p.dueDate && !p.dueTime) return '没识别到日期或时间'
  const parts: string[] = []
  if (p.dueDate) parts.push(humanDate(p.dueDate, new Date(props.nowTs)))
  if (p.dueTime) parts.push(p.dueTime)
  else if (p.dueDate) parts.push('保留原时间')
  if (!p.dueDate && p.dueTime) parts.push('保留原日期')
  return `识别为 ${parts.join(' ')}`
})

const canApplyNatural = computed(
  () => !!naturalPreview.value && (!!naturalPreview.value.dueDate || !!naturalPreview.value.dueTime) && !naturalBusy.value
)

const remindOptions = computed(() => {
  const base = [
    { label: '不提醒', value: 'none' as const },
    { label: '准时', value: 0 }
  ]
  const mins = Array.from(
    new Set([5, 15, 30, 60, 1440, state.settings.defaultRemind, task.value?.remindOffset ?? 0])
  )
    .filter((m) => m > 0)
    .sort((a, b) => a - b)
  return base.concat(
    mins.map((m) => ({
      label: m === 1440 ? '提前 1 天' : m === 60 ? '提前 1 小时' : `提前 ${m} 分钟`,
      value: m
    }))
  )
})

const remindValue = computed(() =>
  completed.value || task.value?.remindOffset === null || task.value?.remindOffset === undefined
    ? 'none'
    : task.value.remindOffset
)

const remindHint = computed(() => {
  const t = task.value
  if (!t) return '到点不会有提醒'
  if (t.completed) return '不提醒'
  if (!t.remindAt) return '到点不会有提醒'
  const at = parseStamp(t.remindAt)
  const when = `${humanDate(ymd(at), new Date(props.nowTs))} ${String(at.getHours()).padStart(2, '0')}:${String(at.getMinutes()).padStart(2, '0')}`
  if (at.getTime() < props.nowTs) return `提醒时间已过：${when}`
  return `${isSnoozed(t) ? '已延后到' : '将在'} ${when} 提醒`
})

const repeatRule = computed(() => task.value?.repeatRule ?? '')
const baseRepeat = computed(() => repeatBase(repeatRule.value))
const doneBased = computed(() => isDoneBased(repeatRule.value))
const repeatValue = computed(() => baseRepeat.value)
const repeatDoneText = computed(() => {
  const t = task.value
  if (!t || !t.repeatRule || t.repeatDoneCount <= 0) return ''
  if (!t.repeatLastDoneAt) return `累计完成 ${t.repeatDoneCount} 次`
  const at = parseStamp(t.repeatLastDoneAt)
  return `累计完成 ${t.repeatDoneCount} 次 · 最近 ${humanDate(ymd(at), new Date(props.nowTs))} ${hm(at)}`
})
const priorityValue = computed(() => task.value?.priority ?? 0)

const priorityOptions = [
  { label: '无', value: 0 },
  { label: '低', value: 1 },
  { label: '中', value: 2 },
  { label: '高', value: 3 }
]

const customDays = ref(3)
const customOpen = ref(false)
const customVisible = computed(() => customOpen.value)
watch(
  () => props.task?.id,
  () => {
    customOpen.value = false
  }
)
function openCustomRepeat() {
  const m = /^interval:(\d+):day$/.exec(baseRepeat.value)
  customDays.value = m ? Number(m[1]) : 3
  customOpen.value = true
}
function applyCustomRepeat() {
  if (!task.value) return
  const n = Math.max(1, Math.min(365, Math.round(customDays.value || 1)))
  patch({ id: task.value.id, repeatRule: doneBased.value ? `done:interval:${n}:day` : `interval:${n}:day` })
  customOpen.value = false
}

const listOptions = computed(() => state.lists.map((l) => ({ label: l.name, value: l.id })))

const dueDate = computed(() => task.value?.dueDate ?? null)
const dueTime = computed(() => task.value?.dueTime ?? null)

function patch(p: Parameters<typeof updateTask>[0]) {
  if (task.value) {
    void updateTask(p)
    flashSaved()
  }
}

function setDate(v: string | null) {
  patch({ id: task.value!.id, dueDate: v })
}
function setTime(v: string | null) {
  patch({ id: task.value!.id, dueTime: v })
}
function quickDate(offset: number) {
  setDate(addDays(today.value, offset))
}
function commitTitle() {
  window.clearTimeout(titleTimer)
  titleTimer = undefined
  const id = editId.value
  if (!id) return
  const v = title.value.trim()
  if (!v) {
    title.value = savedTitle.value
    return
  }
  if (v !== savedTitle.value) {
    savedTitle.value = v
    patch({ id, title: v })
  }
}
function onTitleKeydown(e: KeyboardEvent) {
  if (e.isComposing) return
  if (e.key === 'Enter') {
    e.preventDefault()
    commitTitle()
  }
}
function commitNotes() {
  window.clearTimeout(notesTimer)
  notesTimer = undefined
  const id = editId.value
  if (id && notes.value !== savedNotes.value) {
    savedNotes.value = notes.value
    patch({ id, notes: notes.value })
  }
}
function flashSaved() {
  savedFlash.value = true
  window.clearTimeout(flashTimer)
  flashTimer = window.setTimeout(() => (savedFlash.value = false), 1600)
}
onBeforeUnmount(() => {
  naturalSeq++
  flush()
  window.clearTimeout(flashTimer)
  window.clearTimeout(naturalTimer)
  clearDraftTimers()
})
function setRemind(v: string | number) {
  patch({ id: task.value!.id, remindOffset: v === 'none' ? null : Number(v) })
}
function setRepeat(v: string) {
  if (!task.value) return
  if (v === 'custom') {
    openCustomRepeat()
    return
  }
  customOpen.value = false
  if (v === '') {
    patch({ id: task.value.id, repeatRule: null })
    return
  }
  patch({ id: task.value.id, repeatRule: doneBased.value ? `done:${v}` : v })
}
/** 循环两种算法：按日程 / 按完成 */
function setRepeatMode(done: boolean) {
  if (!task.value || !baseRepeat.value) return
  patch({ id: task.value.id, repeatRule: done ? `done:${baseRepeat.value}` : baseRepeat.value })
}
function setPriority(v: number) {
  patch({ id: task.value!.id, priority: v })
}
function setList(v: number) {
  patch({ id: task.value!.id, listId: v })
}
</script>

<template>
  <aside class="panel">
    <div class="head">
      <span class="eyebrow">{{ task ? '详情' : '概览' }}</span>
      <span class="spacer" />
      <button v-if="task" class="x" title="关闭" @click="$emit('close')">
        <svg viewBox="0 0 14 14"><path d="M4 4l6 6M10 4l-6 6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" /></svg>
      </button>
    </div>

    <template v-if="task">
      <div class="scroll">
        <NInput
          v-model:value="title"
          class="title-input"
          type="textarea"
          :autosize="{ minRows: 1, maxRows: 6 }"
          resize="none"
          :bordered="false"
          placeholder="任务标题"
          @blur="commitTitle"
          @keydown="onTitleKeydown"
        />

        <div v-if="!completed" class="smart">
          <div class="smart-hd">
            <span class="smart-label">一句话改时间</span>
            <span class="smart-hint" :class="{ bad: !!naturalError, on: canApplyNatural }">{{ naturalHint }}</span>
          </div>
          <div class="smart-row">
            <NInput
              v-model:value="naturalText"
              size="small"
              placeholder="明天8点 / 下周一 14:00"
              :input-props="{ spellcheck: false }"
              @keydown.enter.prevent="applyNatural"
            >
              <template #prefix>
                <svg class="smart-ico" viewBox="0 0 16 16" aria-hidden="true">
                  <circle cx="8" cy="8" r="5.4" fill="none" stroke="currentColor" stroke-width="1.15" />
                  <path d="M8 4.8V8l2.2 1.4" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linecap="round" stroke-linejoin="round" />
                </svg>
              </template>
            </NInput>
            <button
              class="smart-btn"
              :disabled="!canApplyNatural"
              title="应用识别到的日期和时间（回车也可以）"
              @click="applyNatural"
            >
              应用
            </button>
          </div>
        </div>

        <div class="field">
          <div class="flabel">日期</div>
          <div class="fbody">
            <NDatePicker
              :formatted-value="dueDate as any"
              value-format="yyyy-MM-dd"
              type="date"
              size="small"
              clearable
              :disabled="completed"
              placeholder="选择日期"
              class="fcontrol"
              @update:formatted-value="(v: any) => setDate(v)"
            />
            <div class="quick">
              <button class="qchip" :class="{ on: dueDate === today }" :disabled="completed" @click="quickDate(0)">今天</button>
              <button class="qchip" :class="{ on: dueDate === addDays(today, 1) }" :disabled="completed" @click="quickDate(1)">明天</button>
              <button class="qchip" :class="{ on: dueDate === addDays(today, 2) }" :disabled="completed" @click="quickDate(2)">后天</button>
              <button class="qchip" :class="{ on: dueDate === nextMonday }" :disabled="completed" @click="setDate(nextMonday)">下周一</button>
              <button class="qchip" :class="{ on: dueDate === nextMonthFirst }" :disabled="completed" @click="setDate(nextMonthFirst)">下月1号</button>
            </div>
          </div>
        </div>

        <div class="field">
          <div class="flabel">时间</div>
          <div class="fbody">
            <NTimePicker
              :formatted-value="dueTime as any"
              format="HH:mm"
              value-format="HH:mm"
              size="small"
              clearable
              :disabled="completed"
              placeholder="选择时间"
              class="fcontrol"
              @update:formatted-value="(v: any) => setTime(v)"
            />
            <div class="quick times">
              <button
                v-for="t in commonTimes"
                :key="t"
                class="qchip num"
                :class="{ on: dueTime === t }"
                :disabled="completed"
                @click="setTime(t)"
              >
                {{ t }}
              </button>
            </div>
          </div>
        </div>

        <div class="field">
          <div class="flabel">提醒</div>
          <div class="fbody">
            <NSelect
              :value="remindValue"
              :options="remindOptions"
              size="small"
              :disabled="completed"
              class="fcontrol"
              @update:value="setRemind"
            />
            <div v-if="!completed" class="fhint">{{ remindHint }}</div>
          </div>
        </div>

        <div class="field">
          <div class="flabel">循环</div>
          <div class="fbody">
            <NSelect
              :value="repeatValue"
              :options="repeatOptions(repeatValue)"
              size="small"
              :disabled="completed"
              placement="top-start"
              :menu-props="{ style: 'max-height: 300px;' }"
              class="fcontrol"
              @update:value="setRepeat"
            />
            <div v-if="baseRepeat" class="fmode">
              <NSwitch :value="doneBased" size="small" :disabled="completed" @update:value="setRepeatMode" />
              <span class="fmode-t">{{ doneBased ? '按完成算' : '按日程算' }}</span>
              <span class="fmode-h">{{ doneBased ? '勾完那一刻起排下一次' : '顺着原定日期往后排' }}</span>
            </div>
            <button
              v-if="!customVisible"
              class="fcustom-link"
              :disabled="completed"
              @click="openCustomRepeat"
            >
              自定义间隔
            </button>
            <div v-if="customVisible" class="fcustom">
              <span>每</span>
              <NInputNumber
                v-model:value="customDays"
                size="tiny"
                :min="1"
                :max="365"
                :disabled="completed"
                class="fcustom-n"
              />
              <span>天</span>
              <button class="fcustom-btn" :disabled="completed" title="按当前循环模式应用" @click="applyCustomRepeat">
                应用
              </button>
              <button class="fcustom-cancel" @click="customOpen = false">取消</button>
            </div>
            <div v-if="repeatDoneText" class="fstats" title="每完成一轮循环自动累计">
              <span class="fstats-dot" />
              <span>{{ repeatDoneText }}</span>
            </div>
          </div>
        </div>

        <div class="field">
          <div class="flabel">优先级</div>
          <div class="fbody">
            <div class="seg">
              <button
                v-for="o in priorityOptions"
                :key="o.value"
                class="segbtn"
                :class="{ on: priorityValue === o.value }"
                :data-p="o.value"
                :disabled="completed"
                @click="setPriority(o.value)"
              >
                {{ o.label }}
              </button>
            </div>
          </div>
        </div>

        <div class="field">
          <div class="flabel">清单</div>
          <div class="fbody">
            <NSelect
              :value="task.listId"
              :options="listOptions"
              size="small"
              :disabled="completed"
              class="fcontrol"
              @update:value="setList"
            />
          </div>
        </div>

        <div class="field notes">
          <div class="flabel">备注</div>
          <div class="fbody">
            <NInput
              v-model:value="notes"
              type="textarea"
              size="small"
              :autosize="{ minRows: 3, maxRows: 8 }"
              placeholder="补充说明、链接、清单…"
              @blur="commitNotes"
            />
          </div>
        </div>

        <div class="metaline">
          <span>创建于 {{ task.createdAt.slice(0, 16) }}</span>
          <span v-if="task.deferCount > 0">· 延期 {{ task.deferCount }} 次</span>
          <span v-if="task.origDueDate">· 原定 {{ task.origDueDate }}</span>
        </div>
      </div>

      <div class="foot">
        <NButton size="small" :type="task.completed ? 'default' : 'primary'" @click="toggleTask(task.id, !task.completed)">
          {{ task.completed ? '取消完成' : '完成' }}
        </NButton>
        <span class="saved" :class="{ flash: savedFlash }" title="修改会自动保存">
          {{ savedFlash ? '已保存' : '修改会自动保存' }}
        </span>
        <span class="spacer" />
        <NPopconfirm
          positive-text="删除"
          negative-text="取消"
          @positive-click="removeTask(task.id)"
        >
          <template #trigger>
            <NButton size="small" quaternary type="error">删除</NButton>
          </template>
          删除这条任务？删除后 8 秒内可以撤销。
        </NPopconfirm>
      </div>
    </template>

    <DetailOverview
      v-else
      :kind="state.filter.kind"
      :now-ts="nowTs"
      @select="$emit('select', $event)"
      @add="$emit('add')"
    />
  </aside>
</template>

<style scoped>
.panel {
  width: 364px;
  flex: 0 0 364px;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: 12px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}
.head {
  height: 44px;
  flex: 0 0 44px;
  display: flex;
  align-items: center;
  padding: 0 10px 0 18px;
  border-bottom: 1px solid var(--hair);
}
.eyebrow {
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
}
.spacer {
  flex: 1;
}
.x {
  width: 26px;
  height: 26px;
  border: 0;
  background: transparent;
  border-radius: 6px;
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
  width: 14px;
  height: 14px;
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 10px 18px 16px;
}
.title-input {
  --n-height: auto !important;
  margin: 2px 0 10px -10px;
  width: calc(100% + 20px);
}
.title-input :deep(.n-input-wrapper) {
  padding-left: 10px;
  padding-right: 10px;
}
.title-input :deep(.n-textarea__textarea-el),
.title-input :deep(.n-input__textarea-el) {
  font-size: 17px !important;
  font-weight: 600;
  color: var(--ink-1);
  padding: 8px 0 !important;
  line-height: 1.4;
}
.title-input :deep(.n-input__textarea-mirror) {
  font-size: 17px !important;
  font-weight: 600;
  padding: 8px 0 !important;
  line-height: 1.4 !important;
}
.title-input :deep(.n-input__border),
.title-input :deep(.n-input__state-border) {
  display: none;
}
.field {
  display: grid;
  grid-template-columns: 52px minmax(0, 1fr);
  align-items: start;
  gap: 8px;
  padding: 7px 0;
}
.flabel {
  font-size: 11.5px;
  color: var(--ink-3);
  line-height: 28px;
}
.fbody {
  min-width: 0;
}
.fcontrol {
  width: 100%;
}
.fmode {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 7px;
}
.fmode-t {
  font-size: 11.5px;
  color: var(--ink-2);
}
.fmode-h {
  font-size: 11px;
  color: var(--ink-3);
}
.fstats {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 6px;
  font-size: 11px;
  color: var(--ink-3);
}
.fstats-dot {
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--accent);
  opacity: 0.6;
}
.fcustom {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-top: 7px;
  font-size: 11px;
  color: var(--ink-3);
}
.fcustom-link {
  display: block;
  margin: 3px 0 0 auto;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink-3);
  font-size: 10.5px;
  cursor: default;
}
.fcustom-link:hover:not(:disabled) {
  color: var(--accent);
}
.fcustom-link:disabled {
  opacity: 0.45;
}
.fcustom-n {
  width: 58px;
}
.fcustom-btn {
  height: 22px;
  padding: 0 7px;
  border: 1px solid var(--hair-2);
  border-radius: 4px;
  background: transparent;
  color: var(--ink-2);
  font-size: 11px;
  cursor: default;
}
.fcustom-btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.fcustom-btn:disabled {
  opacity: 0.45;
}
.fcustom-cancel {
  height: 22px;
  padding: 0 4px;
  border: 0;
  background: transparent;
  color: var(--ink-3);
  font-size: 10.5px;
  cursor: default;
}
.fcustom-cancel:hover {
  color: var(--ink-1);
}
.fhint {
  font-size: 11px;
  color: var(--ink-3);
  margin-top: 4px;
}
.smart {
  margin: 2px 0 6px;
  padding: 9px 10px 10px;
  border: 1px solid var(--hair-2);
  border-radius: 8px;
  background: var(--panel-2);
}
.smart-hd {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin-bottom: 6px;
}
.smart-label {
  flex: 0 0 auto;
  font-size: 11.5px;
  color: var(--ink-2);
}
.smart-hint {
  flex: 1;
  min-width: 0;
  text-align: right;
  font-size: 11px;
  color: var(--ink-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.smart-hint.on {
  color: var(--accent);
}
.smart-hint.bad {
  color: var(--down);
}
.smart-row {
  display: flex;
  align-items: center;
  gap: 6px;
}
.smart-row :deep(.n-input) {
  flex: 1;
  min-width: 0;
}
.smart-ico {
  width: 13px;
  height: 13px;
  color: var(--ink-3);
}
.smart-btn {
  flex: 0 0 auto;
  height: 28px;
  padding: 0 10px;
  border: 0;
  border-radius: 6px;
  background: var(--accent);
  color: var(--accent-ink);
  font-size: 12px;
  cursor: default;
}
.smart-btn:hover:not(:disabled) {
  background: var(--accent-hover);
}
.smart-btn:disabled {
  background: var(--hair-2);
  color: var(--ink-3);
}
.quick {
  display: flex;
  flex-wrap: wrap;
  gap: 5px 3px;
  margin-top: 6px;
}
.times .qchip {
  font-size: 10.5px;
  padding: 1px 5px;
}
.qchip {
  border: 1px solid var(--hair-2);
  background: transparent;
  color: var(--ink-2);
  font-size: 11.5px;
  border-radius: 999px;
  padding: 1px 7px;
  cursor: default;
}
.qchip:hover {
  background: var(--hover);
}
.qchip:disabled {
  opacity: 0.55;
}
.qchip:disabled:hover {
  background: transparent;
}
.qchip.on {
  background: var(--accent-soft);
  border-color: transparent;
  color: var(--accent);
}
.seg {
  display: flex;
  background: var(--panel-2);
  border-radius: 6px;
  padding: 2px;
  gap: 2px;
}
.segbtn {
  flex: 1;
  height: 24px;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--ink-3);
  font-size: 12px;
  cursor: default;
}
.segbtn:hover {
  color: var(--ink-1);
}
.segbtn:disabled {
  opacity: 0.45;
  cursor: default;
}
.segbtn.on {
  background: var(--bg);
  color: var(--ink-1);
  box-shadow: 0 1px 2px rgba(15, 35, 34, 0.08);
}
.segbtn.on[data-p='3'] {
  color: var(--down);
}
.segbtn.on[data-p='2'] {
  color: var(--warn);
}
.segbtn.on[data-p='1'] {
  color: var(--info);
}
.field.notes {
  padding-bottom: 4px;
}
.metaline {
  display: flex;
  gap: 6px;
  flex-wrap: wrap;
  font-size: 11px;
  color: var(--ink-3);
  border-top: 1px solid var(--hair);
  margin-top: 12px;
  padding-top: 10px;
}
.foot {
  flex: 0 0 52px;
  height: 52px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 16px;
  border-top: 1px solid var(--hair);
}
.saved {
  font-size: 11px;
  color: var(--ink-3);
  white-space: nowrap;
}
.saved.flash {
  color: var(--ok);
}
</style>
