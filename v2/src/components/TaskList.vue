<script setup lang="ts">
import { computed } from 'vue'
import type { Task } from '@/api/types'
import TaskRow from './TaskRow.vue'
import { hm, weekdayLabel, ymd } from '@/lib/date'
import { effectiveDate, effectiveTime } from '@/lib/taskTime'
import type { FilterKind } from '@/stores/app'

const props = defineProps<{
  tasks: Task[]
  kind: FilterKind
  nowTs: number
  selectedId?: number | null
}>()

defineEmits<{
  (e: 'select', id: number): void
  (e: 'toggle', id: number, done: boolean): void
}>()

type Item = { kind: 'task'; task: Task } | { kind: 'now' }
interface Group {
  key: string
  label: string
  date?: string
  items: Item[]
  count: number
}

function monthDay(s: string) {
  const d = new Date(`${s}T00:00:00`)
  return `${d.getMonth() + 1}月${d.getDate()}日`
}

function dateWithWeekday(s: string) {
  return `${monthDay(s)} ${weekdayLabel(s)}`
}

function build(): Group[] {
  const now = new Date(props.nowTs)
  const today = ymd(now)
  const nowHM = hm(now)
  const tasks = props.tasks

  if (props.kind === 'done') {
    const done = [...tasks].sort((a, b) => (b.completedAt ?? '').localeCompare(a.completedAt ?? ''))
    return done.length ? [{ key: 'done', label: '已完成', items: done.map((t) => ({ kind: 'task', task: t })), count: done.length }] : []
  }

  const overdue: Task[] = []
  const buckets: Record<string, Task[]> = { allday: [], am: [], pm: [], eve: [], today: [], tomorrow: [], later: [], none: [] }

  for (const t of tasks) {
    const date = effectiveDate(t)
    if (!date) {
      buckets.none.push(t)
      continue
    }
    const time = effectiveTime(t)
    const dueAt = new Date(`${date}T${time || '23:59'}:00`).getTime()
    if (props.kind === 'today') {
      if (dueAt < props.nowTs) {
        overdue.push(t)
        continue
      }
      if (!time) {
        buckets.allday.push(t)
        continue
      }
      const h = Number(time.slice(0, 2))
      buckets[h < 12 ? 'am' : h < 18 ? 'pm' : 'eve'].push(t)
      continue
    }
    if (dueAt < props.nowTs) overdue.push(t)
    else if (date === today) buckets.today.push(t)
    else if (date === ymd(new Date(props.nowTs + 86400000))) buckets.tomorrow.push(t)
    else buckets.later.push(t)
  }

  const groups: Group[] = []
  const push = (key: string, label: string, list: Task[], date?: string) => {
    if (!list.length) return
    groups.push({ key, label, date, items: list.map((t) => ({ kind: 'task', task: t })), count: list.length })
  }
  push('overdue', '已逾期', overdue)

  if (props.kind === 'today') {
    push('allday', '全天', buckets.allday)
    const period: Array<[string, string, [number, number]]> = [
      ['am', '上午', [0, 12]],
      ['pm', '下午', [12, 18]],
      ['eve', '晚上', [18, 24]]
    ]
    const nowH = now.getHours()
    for (const [key, label, [from, to]] of period) {
      const list = buckets[key]
      const isNow = nowH >= from && nowH < to
      const items: Item[] = list.map((t) => ({ kind: 'task', task: t }))
      if (isNow) {
        const idx = items.findIndex((it) => {
          if (it.kind !== 'task') return false
          const taskTime = effectiveTime(it.task)
          return !!taskTime && taskTime > nowHM
        })
        items.splice(idx < 0 ? items.length : idx, 0, { kind: 'now' })
        // 当前时段即使没有任务，也把“现在”这条时间线露出来，避免用户以为没提示
        groups.push({ key, label, items, count: list.length })
      } else if (items.length) {
        groups.push({ key, label, items, count: list.length })
      }
    }
    push('none', '未排时间', buckets.none)
  } else {
    push('today', '今天', buckets.today, monthDay(today))
    push('tomorrow', '明天', buckets.tomorrow, monthDay(ymd(new Date(props.nowTs + 86400000))))
    const laterDates = [...new Set(buckets.later.map((t) => effectiveDate(t)).filter((d): d is string => !!d))].sort()
    for (const d of laterDates) {
      push(`later-${d}`, '之后', buckets.later.filter((t) => effectiveDate(t) === d), dateWithWeekday(d))
    }
    push('none', '未排时间', buckets.none)
  }
  return groups
}

const groups = computed(build)
const total = computed(() => props.tasks.length)
const nowText = computed(() => hm(new Date(props.nowTs)))
</script>

<template>
  <div v-if="total === 0" class="empty-slot">
    <slot name="empty" />
  </div>
  <div v-else class="list">
    <section v-for="g in groups" :key="g.key" class="group">
      <div class="ghead">
        <span class="glabel">{{ g.label }}</span>
        <span v-if="g.date" class="gdate">{{ g.date }}</span>
        <span v-if="g.count" class="gcount num">{{ g.count }}</span>
      </div>
      <div class="grows">
        <template v-for="(it, i) in g.items" :key="it.kind === 'task' ? it.task.id : `now-${g.key}`">
          <div v-if="it.kind === 'now'" class="now-row">
            <div class="now-gutter">
              <span class="now-t num">{{ nowText }}</span>
              <span class="now-dot" />
            </div>
            <div class="now-line">
              <span class="now-label">现在</span>
            </div>
          </div>
          <TaskRow
            v-else
            :task="it.task"
            :selected="it.task.id === selectedId"
            :now-ts="nowTs"
            :show-date="kind !== 'today'"
            :show-list="kind !== 'list'"
            @select="$emit('select', $event)"
            @toggle="(id, done) => $emit('toggle', id, done)"
          />
        </template>
      </div>
    </section>
    <div class="tail" />
  </div>
</template>

<style scoped>
.list {
  padding-bottom: 8px;
}
.group {
  position: relative;
}
.ghead {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 16px 4px 6px;
  position: sticky;
  top: 0;
  z-index: 2;
  background: var(--bg);
  box-shadow: 0 -6px 0 var(--bg);
}
.glabel {
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
}
.gdate {
  margin-left: -4px;
  font-size: 10.5px;
  color: var(--ink-3);
  opacity: 0.72;
}
.gdate::before {
  content: '·';
  margin-right: 5px;
  opacity: 0.55;
}
.gcount {
  font-size: 10.5px;
  color: var(--ink-3);
  opacity: 0.7;
}
.grows {
  position: relative;
}
.grows::before {
  content: '';
  position: absolute;
  left: 76px;
  top: 6px;
  bottom: 6px;
  width: 1px;
  background: var(--hair);
}
.now-row {
  height: 26px;
  display: grid;
  grid-template-columns: 92px minmax(0, 1fr);
  align-items: center;
}
.now-gutter {
  position: relative;
  height: 100%;
}
.now-t {
  position: absolute;
  right: 26px;
  top: 50%;
  transform: translateY(-50%);
  font-size: 11.5px;
  color: var(--accent);
  font-weight: 600;
}
.now-dot {
  position: absolute;
  right: 13px;
  top: 50%;
  transform: translateY(-50%);
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
}
.now-line {
  position: relative;
  height: 1px;
  background: linear-gradient(
    90deg,
    var(--accent) 0%,
    color-mix(in srgb, var(--accent) 18%, transparent) 62%,
    transparent 100%
  );
  opacity: 0.7;
}
.now-label {
  position: absolute;
  left: 0;
  top: -8px;
  font-size: 10px;
  letter-spacing: 0.12em;
  color: var(--accent);
  background: var(--bg);
  padding: 0 8px 0 0;
  line-height: 14px;
}
.empty-slot {
  flex: 1;
  display: flex;
}
.tail {
  height: 24px;
}
</style>
