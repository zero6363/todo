<script setup lang="ts">
import { computed } from 'vue'
import type { Task } from '@/api/types'
import { humanDate, weekdayLabel, ymd } from '@/lib/date'
import { effectiveAt, effectiveDate, effectiveTime } from '@/lib/taskTime'
import { repeatLabel } from '@/lib/repeat'

const props = defineProps<{
  task: Task
  selected: boolean
  nowTs: number
  showDate?: boolean
  showList?: boolean
}>()

defineEmits<{
  (e: 'select', id: number): void
  (e: 'toggle', id: number, done: boolean): void
}>()

const now = computed(() => new Date(props.nowTs))

const overdue = computed(() => {
  if (props.task.completed) return false
  const at = effectiveAt(props.task)
  return at !== null && at < props.nowTs
})

function monthDay(s: string) {
  const d = new Date(`${s}T00:00:00`)
  return `${d.getMonth() + 1}月${d.getDate()}日`
}

const dateText = computed(() => {
  const t = props.task
  const date = effectiveDate(t)
  if (!date) return ''
  if (props.showDate || date !== ymd(now.value)) {
    const base = humanDate(date, now.value)
    // 已完成列表里把“昨天”补成“昨天 · 12月3日”，回看时不用再心算日期。
    if (props.task.completed && ['今天', '昨天', '明天', '后天'].includes(base)) {
      return `${base} · ${monthDay(date)} ${weekdayLabel(date)}`
    }
    return base
  }
  return ''
})

const timeText = computed(() => effectiveTime(props.task) || '')

const listText = computed(() => props.task.listName || '')

const priText = computed(() => (props.task.priority > 0 ? '!'.repeat(props.task.priority) : ''))
</script>

<template>
  <div
    class="row"
    :class="{ done: task.completed, sel: selected }"
    @click="$emit('select', task.id)"
  >
    <div class="gutter">
      <button
        class="check"
        :class="{ on: task.completed }"
        :title="task.completed ? '标记为未完成' : '完成'"
        @click.stop="$emit('toggle', task.id, !task.completed)"
      >
        <svg v-if="task.completed" viewBox="0 0 16 16" aria-hidden="true">
          <path d="M4 8.4l2.4 2.4L12 5.4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
      <span class="tick" />
      <span class="time num" :class="{ over: overdue }">{{ timeText }}</span>
    </div>

    <div class="body">
      <div class="title" :title="task.title">{{ task.title }}</div>
      <div class="meta">
        <span v-if="dateText" class="m date">{{ dateText }}</span>
        <span v-if="task.repeatRule" class="m">
          <svg class="mi" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M3.2 2.4h4.2a2.4 2.4 0 012.4 2.4v.6M8.8 9.6H4.6a2.4 2.4 0 01-2.4-2.4v-.6" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" />
            <path d="M7.2 1.2l1.2 1.2-1.2 1.2M4.8 10.8L3.6 9.6l1.2-1.2" fill="none" stroke="currentColor" stroke-width="1" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          {{ repeatLabel(task.repeatRule) }}
        </span>
        <span v-if="task.repeatRule && task.repeatDoneCount > 0" class="m done-count">
          累计 {{ task.repeatDoneCount }} 次
        </span>
        <span v-if="task.priority > 0" class="m pri" :data-p="task.priority">{{ priText }}</span>
        <span v-if="task.deferCount > 0" class="m defer">延期 {{ task.deferCount }} 次</span>
        <span v-if="listText && showList !== false" class="m dim" :title="listText">{{ listText }}</span>
        <span v-if="task.notes" class="m dim note">
          <svg class="mi" viewBox="0 0 12 12" aria-hidden="true">
            <path d="M2.4 2.4h7.2v5.4L7.2 10.2H2.4z" fill="none" stroke="currentColor" stroke-width="1" stroke-linejoin="round" />
            <path d="M4 4.6h4M4 6.4h2.6" stroke="currentColor" stroke-width="1" stroke-linecap="round" />
          </svg>
        </span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.row {
  min-height: 52px;
  height: auto;
  display: grid;
  grid-template-columns: 92px minmax(0, 1fr);
  align-items: center;
  padding: 6px 0;
  border-radius: 8px;
  cursor: default;
  position: relative;
}
.row:hover {
  background: var(--hover);
}
.row.sel {
  background: var(--panel-2);
}
.row.sel::after {
  content: '';
  position: absolute;
  inset: 7px auto 7px 0;
  width: 2px;
  border-radius: 2px;
  background: var(--ink-3);
  opacity: 0.45;
}
.gutter {
  position: relative;
  height: 100%;
}
.check {
  position: absolute;
  left: 2px;
  top: 50%;
  transform: translateY(-50%);
  width: 17px;
  height: 17px;
  border-radius: 50%;
  border: 1.4px solid rgba(16, 38, 38, 0.26);
  background: transparent;
  color: #fff;
  padding: 0;
  display: grid;
  place-items: center;
  cursor: default;
  transition: border-color 0.12s, background 0.12s;
}
.check:hover {
  border-color: var(--accent);
  background: var(--accent-soft);
}
.check.on {
  background: var(--accent);
  border-color: var(--accent);
}
.check svg {
  width: 12px;
  height: 12px;
}
.tick {
  position: absolute;
  left: 66px;
  top: 50%;
  width: 20px;
  height: 1px;
  background: var(--tick);
}
.time {
  position: absolute;
  right: 26px;
  top: 50%;
  transform: translateY(-50%);
  font-size: 13.5px;
  color: var(--ink-2);
  letter-spacing: 0.01em;
}
.time.over {
  color: var(--down);
}
.body {
  min-width: 0;
  padding: 2px 18px 2px 0;
}
.title {
  font-size: 14.5px;
  font-weight: 500;
  color: var(--ink-1);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: 1.35;
}
.meta {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px 10px;
  margin-top: 2px;
  min-height: 16px;
  font-size: 11.5px;
  color: var(--ink-3);
  overflow: visible;
}
.m {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  white-space: nowrap;
}
.mi {
  width: 11px;
  height: 11px;
}
.m.date {
  color: var(--ink-3);
}
.m.dim {
  opacity: 0.85;
}
.m.pri[data-p='1'] {
  color: var(--info);
}
.m.pri[data-p='2'] {
  color: var(--warn);
}
.m.pri[data-p='3'] {
  color: var(--down);
}
.m.defer {
  color: var(--warn);
}
.m.done-count {
  color: var(--ink-3);
  opacity: 0.8;
}
.row.done .title {
  color: var(--ink-3);
  text-decoration: line-through;
  text-decoration-color: rgba(16, 38, 38, 0.25);
  font-weight: 400;
}
.row.done .time {
  color: var(--ink-3);
  opacity: 0.7;
}
</style>
