import { computed, reactive } from 'vue'
import { api } from '@/api'
import type { Settings, Task, TaskList, TaskPatch, TaskTiming } from '@/api/types'
import { ymd } from '@/lib/date'

export type FilterKind = 'today' | 'all' | 'done' | 'list'
export interface Filter {
  kind: FilterKind
  listId?: number
}

const defaultSettings: Settings = {
  nagOn: true,
  nagEvery: 30,
  snoozeSet: [10, 30, 60],
  defaultRemind: 15,
  defaultClock: '14:00',
  morningClock: '08:00',
  accent: 'teal'
}

export const state = reactive({
  loading: true,
  error: '',
  tasks: [] as Task[],
  lists: [] as TaskList[],
  settings: { ...defaultSettings },
  dbPath: '',
  filter: { kind: 'today' } as Filter,
  selectedId: null as number | null,
  reminders: [] as Task[],
  nowTs: Date.now(),
  settingsOpen: false
})

export const selected = computed<Task | null>(
  () => state.tasks.find((t) => t.id === state.selectedId) ?? null
)

export const currentTitle = computed(() => {
  if (state.filter.kind === 'today') return '今天'
  if (state.filter.kind === 'all') return '全部'
  if (state.filter.kind === 'done') return '已完成'
  return state.lists.find((l) => l.id === state.filter.listId)?.name ?? '清单'
})

export const counts = computed(() => {
  const today = ymd(new Date(state.nowTs))
  let todayN = 0
  let allN = 0
  let doneN = 0
  const byList: Record<number, number> = {}
  for (const t of state.tasks) {
    if (t.completed) {
      doneN++
      continue
    }
    allN++
    if (t.listId) byList[t.listId] = (byList[t.listId] ?? 0) + 1
    if (t.dueDate && t.dueDate <= today) todayN++
    if (!t.dueDate) todayN++
  }
  return { today: todayN, all: allN, done: doneN, byList }
})

export const visibleTasks = computed(() => {
  const today = ymd(new Date(state.nowTs))
  return state.tasks.filter((t) => {
    switch (state.filter.kind) {
      case 'today':
        return !t.completed && (!t.dueDate || t.dueDate <= today)
      case 'done':
        return t.completed
      case 'list':
        return !t.completed && t.listId === state.filter.listId
      default:
        return !t.completed
    }
  })
})

/** 把详情切到当前列表的第一条；列表空就回到概览 */
export function selectFirstVisible() {
  state.selectedId = visibleTasks.value[0]?.id ?? null
}

/** 只有「当前选中的任务已经不在列表里」才顺延，用户主动关掉的详情不要自己弹回来 */
function reconcileSelection() {
  if (state.selectedId === null) return
  if (!visibleTasks.value.some((t) => t.id === state.selectedId)) selectFirstVisible()
}

let loadedOnce = false

export async function load() {
  try {
    const b = await api.bootstrap()
    state.tasks = b.tasks
    state.lists = b.lists
    state.settings = b.settings
    state.dbPath = b.dbPath
    state.error = ''
    if (!loadedOnce) {
      loadedOnce = true
      if (state.selectedId === null) selectFirstVisible()
    } else {
      reconcileSelection()
    }
  } catch (e) {
    state.error = String(e)
  } finally {
    state.loading = false
  }
}

export async function refresh() {
  const b = await api.bootstrap()
  state.tasks = b.tasks
  state.lists = b.lists
  state.settings = b.settings
  reconcileSelection()
}

export async function addTask(text: string, timing?: TaskTiming): Promise<number | null> {
  const clean = text.trim()
  if (!clean) return null
  try {
    const id = await api.addTask(clean, timing)
    state.filter = { kind: 'today' }
    await refresh()
    // 加的是今天/逾期的任务就顺手打开它；排到以后的不抢当前选中
    if (visibleTasks.value.some((t) => t.id === id)) state.selectedId = id
    return id
  } catch (e) {
    state.error = String(e)
    return null
  }
}

export async function updateTask(patch: TaskPatch) {
  try {
    await api.updateTask(patch)
    await refresh()
  } catch (e) {
    state.error = String(e)
  }
}

export async function toggleTask(id: number, done: boolean) {
  try {
    await api.toggleTask(id, done)
    await refresh()
    state.reminders = state.reminders.filter((t) => t.id !== id)
  } catch (e) {
    state.error = String(e)
  }
}

export async function removeTask(id: number) {
  try {
    const wasSelected = state.selectedId === id
    let fallback: number | null = null
    if (wasSelected) {
      const list = visibleTasks.value
      const idx = list.findIndex((t) => t.id === id)
      fallback = list[idx + 1]?.id ?? list[idx - 1]?.id ?? null
    }
    await api.deleteTask(id)
    if (wasSelected) state.selectedId = fallback
    await refresh()
  } catch (e) {
    state.error = String(e)
  }
}

export async function snoozeTask(id: number, minutes: number) {
  try {
    await api.snoozeTask(id, minutes)
    state.reminders = state.reminders.filter((t) => t.id !== id)
    await refresh()
  } catch (e) {
    state.error = String(e)
  }
}

export async function rescheduleTask(id: number, date: string | null, time: string | null) {
  try {
    await api.rescheduleTask(id, date, time)
    state.reminders = state.reminders.filter((t) => t.id !== id)
    await refresh()
  } catch (e) {
    state.error = String(e)
  }
}

export async function saveSettings(s: Settings) {
  await api.saveSettings(s)
  state.settings = s
}

export function enqueueReminders(list: Task[]) {
  const known = new Set(state.reminders.map((t) => t.id))
  for (const t of list) if (!known.has(t.id)) state.reminders.push(t)
}

export function dismissReminder(id: number) {
  state.reminders = state.reminders.filter((t) => t.id !== id)
}

export function select(id: number | null) {
  state.selectedId = id
}

let ticker: number | undefined
export function startClock() {
  if (ticker) return
  ticker = window.setInterval(() => {
    state.nowTs = Date.now()
  }, 20000)
}
