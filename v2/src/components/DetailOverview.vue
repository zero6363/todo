<script setup lang="ts">
/**
 * 详情面板没选中任务时的概览。
 * 不在中间放一张“请选一条”的空图：先把今天的账、接下来几条和下一步动作摆出来。
 */
import { computed } from 'vue'
import type { Task } from '@/api/types'
import type { FilterKind } from '@/stores/app'
import { state, visibleTasks } from '@/stores/app'
import { humanDate, weekdayLabel, ymd } from '@/lib/date'
import { effectiveDate, effectiveTime, effectiveAt } from '@/lib/taskTime'

const props = defineProps<{ kind: FilterKind; nowTs: number }>()
const emit = defineEmits<{
  (e: 'select', id: number): void
  (e: 'add'): void
}>()

const now = computed(() => new Date(props.nowTs))
const today = computed(() => ymd(now.value))
// 概览只统计当前视图；空清单不应该再显示“全部清单还有 9 件”
const scoped = computed(() => visibleTasks.value)
const open = computed(() => scoped.value.filter((t) => !t.completed))
const doneCount = computed(() => scoped.value.filter((t) => t.completed).length)
const todayOpen = computed(
  () => open.value.filter((t) => {
    const date = effectiveDate(t)
    return !date || date <= today.value
  }).length
)
const overdue = computed(
  () =>
    open.value.filter((t) => {
      const at = effectiveAt(t)
      return at !== null && at < props.nowTs
    }).length
)
const doneToday = computed(
  () => scoped.value.filter((t) => t.completed && (t.completedAt ?? '').startsWith(today.value)).length
)
const doneLists = computed(
  () => new Set(scoped.value.filter((t) => t.completed && t.listId).map((t) => t.listId)).size
)
const listName = computed(
  () => state.lists.find((l) => l.id === state.filter.listId)?.name ?? '这个清单'
)

const stamp = computed(() => {
  const d = now.value
  return {
    md: `${String(d.getMonth() + 1).padStart(2, '0')}.${String(d.getDate()).padStart(2, '0')}`,
    week: weekdayLabel(today.value)
  }
})

const first = computed(() => visibleTasks.value[0] ?? null)
const searching = computed(() => !!state.searchQuery.trim())

const next = computed(() => {
  const key = (t: Task) => `${effectiveDate(t) ?? '9999-99-99'} ${effectiveTime(t) ?? '99:99'}`
  return [...visibleTasks.value].sort((a, b) => key(a).localeCompare(key(b))).slice(0, 4)
})

function when(t: Task) {
  const date = effectiveDate(t)
  if (!date) return '未排'
  const head = humanDate(date, now.value)
  return effectiveTime(t) ? `${head} ${effectiveTime(t)}` : head
}

const lead = computed(() => {
  if (searching.value) {
    const where = state.searchAll ? '全部任务' : '当前视图'
    return visibleTasks.value.length ? `${where}找到 ${visibleTasks.value.length} 条` : `${where}没有匹配的任务`
  }
  if (props.kind === 'done') return `已完成 ${doneCount.value} 条`
  if (props.kind === 'list') {
    if (open.value.length === 0) return `${listName.value}还没有未完成任务`
    if (todayOpen.value > 0) return `${listName.value}今天还有 ${todayOpen.value} 件`
    return `${listName.value}还有 ${open.value.length} 件未完成`
  }
  if (props.kind === 'today') {
    return todayOpen.value > 0 ? `今天还有 ${todayOpen.value} 件` : '今天清空了'
  }
  if (todayOpen.value > 0) return `今天还有 ${todayOpen.value} 件`
  if (open.value.length > 0) return `还有 ${open.value.length} 件未完成`
  return '今天还没有安排'
})

const sub = computed(() => {
  if (searching.value) return '下方数字按当前搜索结果统计；清空搜索可回到完整概览。'
  if (props.kind === 'done') return '按完成时间倒序；点开一条可以取消完成或改备注。'
  if (props.kind === 'list') return '数字只统计这个清单；没有排时间的任务也会算进「今天」。'
  if (props.kind === 'today') return '「今天」包含没有排时间的任务，未排时间在列表末尾。'
  return '数字统计全部清单；没有排时间的任务也会算进「今天」。'
})
</script>

<template>
  <div class="ov">
    <div class="dateblock">
      <span class="eyebrow">今天</span>
      <strong class="big num">{{ stamp.md }}</strong>
      <span class="week">{{ stamp.week }} · {{ kind === 'done' ? '已完成' : '待办' }}</span>
    </div>

    <p class="lead">{{ lead }}</p>
    <p class="sub">{{ sub }}</p>

    <div v-if="kind === 'done'" class="metrics">
      <div class="metric">
        <b class="num">{{ doneCount }}</b>
        <span>已完成</span>
      </div>
      <div class="metric">
        <b class="num">{{ doneToday }}</b>
        <span>今天完成</span>
      </div>
      <div class="metric">
        <b class="num">{{ doneLists }}</b>
        <span>涉及清单</span>
      </div>
    </div>

    <div v-else class="metrics">
      <div class="metric">
        <b class="num">{{ todayOpen }}</b>
        <span title="包含没有排时间的任务">今天 / 未排</span>
      </div>
      <div class="metric">
        <b class="num" :class="{ hot: overdue > 0 }">{{ overdue }}</b>
        <span>逾期</span>
      </div>
      <div class="metric">
        <b class="num">{{ doneToday }}</b>
        <span>今天完成</span>
      </div>
    </div>

    <div v-if="next.length && kind !== 'done'" class="next">
      <div class="sec-h">接下来</div>
      <button v-for="t in next" :key="t.id" class="next-row" @click="emit('select', t.id)">
        <span class="when num">{{ when(t) }}</span>
        <span class="title">{{ t.title }}</span>
        <svg class="chev" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M3.5 2.5L6 5l-2.5 2.5" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" stroke-linejoin="round" />
        </svg>
      </button>
      <p class="keys"><span class="key">N</span> 快速添加　<span class="key">Esc</span> 收起详情</p>
    </div>

    <div v-else-if="kind === 'done'" class="guide">
      <div class="guide-h">已完成</div>
      <p>完成任务后会归档到左侧「已完成」；点开一条可以取消完成。</p>
    </div>

    <div v-else class="guide">
      <div class="guide-h">从这里开始</div>
      <p>在上方输入框写一句，例如「明天下午三点 评审」；想精确一点，点输入框右边的日历。</p>
      <p class="hint"><span class="key">N</span> 聚焦输入框　<span class="key">Esc</span> 收起详情</p>
    </div>

    <div class="ov-foot">
      <button v-if="first" class="obtn primary" @click="emit('select', first.id)">看第一条</button>
      <button class="obtn" @click="emit('add')">写一条</button>
    </div>
  </div>
</template>

<style scoped>
.ov {
  flex: 1;
  min-height: 0;
  display: flex;
  flex-direction: column;
  padding: 22px 20px 18px;
  overflow: auto;
}
.eyebrow {
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
}
.dateblock {
  display: grid;
  grid-template-columns: 1fr auto;
  grid-template-rows: auto auto;
  align-items: end;
  column-gap: 8px;
}
.dateblock .eyebrow {
  grid-column: 1 / 2;
  grid-row: 1;
}
.big {
  grid-column: 1 / 2;
  grid-row: 2;
  font-size: 50px;
  line-height: 0.98;
  letter-spacing: -0.045em;
  color: var(--ink-1);
  margin-top: 6px;
}
.week {
  grid-column: 2 / 3;
  grid-row: 2;
  font-size: 11.5px;
  color: var(--ink-3);
  padding-bottom: 5px;
}
.lead {
  margin: 20px 0 4px;
  font-size: 15px;
  font-weight: 600;
  color: var(--ink-1);
}
.sub {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.6;
  color: var(--ink-3);
}
.metrics {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  margin: 18px 0 4px;
  border-top: 1px solid var(--hair);
  border-bottom: 1px solid var(--hair);
}
.metric {
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding: 10px 0 9px;
}
.metric + .metric {
  border-left: 1px solid var(--hair);
  padding-left: 14px;
}
.metric b {
  font-size: 20px;
  line-height: 1;
  font-weight: 500;
  color: var(--ink-1);
}
.metric b.hot {
  color: var(--down);
}
.metric span {
  font-size: 10.5px;
  color: var(--ink-3);
}
.next {
  margin-top: 18px;
}
.sec-h {
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
  margin-bottom: 6px;
}
.next-row {
  width: 100%;
  min-height: 34px;
  display: grid;
  grid-template-columns: 86px minmax(0, 1fr) 10px;
  align-items: center;
  gap: 8px;
  padding: 0 4px;
  border: 0;
  border-top: 1px solid var(--hair);
  background: transparent;
  color: var(--ink-1);
  text-align: left;
  cursor: default;
}
.next-row:hover {
  background: var(--hover);
}
.when {
  font-size: 11px;
  color: var(--ink-3);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.title {
  font-size: 12.5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.chev {
  width: 10px;
  height: 10px;
  color: var(--ink-3);
}
.keys {
  margin: 8px 0 0;
  padding: 0 4px;
  font-size: 10.5px;
  color: var(--ink-3);
}
.key {
  display: inline-block;
  min-width: 16px;
  padding: 0 4px;
  border: 1px solid var(--hair-2);
  border-radius: 3px;
  font-family: var(--font-num);
  font-size: 10px;
  line-height: 16px;
  text-align: center;
  color: var(--ink-3);
}
.guide {
  margin-top: 18px;
  padding: 12px 14px;
  border-radius: var(--r-control);
  background: var(--panel-2);
}
.guide-h {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--ink-2);
  margin-bottom: 4px;
}
.guide p {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.65;
  color: var(--ink-3);
}
.guide .hint {
  margin-top: 8px;
}
.ov-foot {
  margin-top: auto;
  padding-top: 18px;
  display: flex;
  gap: 8px;
}
.obtn {
  height: 30px;
  padding: 0 13px;
  border: 1px solid var(--border);
  border-radius: var(--r-control);
  background: transparent;
  color: var(--ink-1);
  font-size: 12px;
  cursor: default;
}
.obtn:hover {
  background: var(--hover);
}
.obtn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--accent-ink);
  font-weight: 500;
}
.obtn.primary:hover {
  background: var(--accent-hover);
}
</style>
