import { computed, reactive } from 'vue'
import { api } from '@/api'
import type { Settings, Task, TaskList, TaskPatch, TaskTiming } from '@/api/types'
import { ymd } from '@/lib/date'
import { effectiveDate } from '@/lib/taskTime'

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
  accent: 'teal',
  startView: 'all'
}

export const state = reactive({
  loading: true,
  error: '',
  tasks: [] as Task[],
  lists: [] as TaskList[],
  settings: { ...defaultSettings },
  dbPath: '',
  filter: { kind: 'all' } as Filter,
  searchQuery: '',
  /** 搜索时是否跨当前视图（默认只在当前视图里搜） */
  searchAll: false,
  selectedId: null as number | null,
  reminders: [] as Task[],
  undo: null as { taskId: number; title: string } | null,
  undoDelete: null as { taskId: number; title: string } | null,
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
  let undatedN = 0
  let allN = 0
  let doneN = 0
  const byList: Record<number, number> = {}
  const doneByList: Record<number, number> = {}
  for (const t of state.tasks) {
    if (t.completed) {
      doneN++
      if (t.listId) doneByList[t.listId] = (doneByList[t.listId] ?? 0) + 1
      continue
    }
    allN++
    if (t.listId) byList[t.listId] = (byList[t.listId] ?? 0) + 1
    const date = effectiveDate(t)
    if (date && date <= today) todayN++
    if (!date) {
      todayN++
      undatedN++
    }
  }
  return { today: todayN, undated: undatedN, all: allN, done: doneN, byList, doneByList }
})

export const visibleTasks = computed(() => {
  const today = ymd(new Date(state.nowTs))
  const terms = state.searchQuery.trim().toLocaleLowerCase().split(/\s+/).filter(Boolean)
  const searching = terms.length > 0
  return state.tasks.filter((t) => {
    let inView = false
    switch (state.filter.kind) {
      case 'today': {
        const date = effectiveDate(t)
        inView = !t.completed && (!date || date <= today)
        break
      }
      case 'done':
        inView = t.completed
        break
      case 'list':
        inView = !t.completed && t.listId === state.filter.listId
        break
      default:
        inView = !t.completed
        break
    }
    // 搜索框右侧的「全部」打开时，允许跨清单、跨状态找
    if (!inView && !(searching && state.searchAll)) return false
    if (!terms.length) return true

    const haystack = [t.title, t.notes, t.listName, t.dueDate ?? '', t.dueTime ?? '', t.snoozeUntil ?? '']
      .join('\n')
      .toLocaleLowerCase()
    return terms.every((term) => haystack.includes(term))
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
      state.filter = { kind: state.settings.startView === 'today' ? 'today' : 'all' }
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

export async function addTask(
  text: string,
  timing?: TaskTiming,
  listId?: number | null
): Promise<number | null> {
  const clean = text.trim()
  if (!clean) return null
  try {
    const id = await api.addTask(clean, timing, listId)
    await refresh()
    // 当前筛选看不到新任务（比如在「已完成」、别的清单，或搜索词把它挡住了）
    // 时切到「全部」；如果还处于搜索态，必须把搜索词一起清掉，否则新任务仍然不可见。
    if (!visibleTasks.value.some((t) => t.id === id)) {
      state.filter = { kind: 'all' }
      state.searchAll = false
      if (state.searchQuery.trim()) state.searchQuery = ''
    }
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

let undoTimer: number | undefined

function clearUndo() {
  if (undoTimer) window.clearTimeout(undoTimer)
  undoTimer = undefined
  state.undo = null
}

export async function toggleTask(id: number, done: boolean) {
  const before = state.tasks.find((t) => t.id === id)
  try {
    await api.toggleTask(id, done)
    await refresh()
    state.reminders = state.reminders.filter((t) => t.id !== id)
    if (done) {
      clearUndo()
      state.undo = { taskId: id, title: before?.title ?? '这条任务' }
      undoTimer = window.setTimeout(() => {
        state.undo = null
        undoTimer = undefined
      }, 6000)
    } else if (state.undo?.taskId === id) {
      clearUndo()
    }
  } catch (e) {
    state.error = String(e)
  }
}

export async function undoComplete() {
  const pending = state.undo
  if (!pending) return
  clearUndo()
  await toggleTask(pending.taskId, false)
}

export function dismissUndo() {
  clearUndo()
}

let undoDeleteTimer: number | undefined

function clearUndoDelete() {
  if (undoDeleteTimer) window.clearTimeout(undoDeleteTimer)
  undoDeleteTimer = undefined
  state.undoDelete = null
}

export async function removeTask(id: number) {
  try {
    const before = state.tasks.find((t) => t.id === id)
    const wasSelected = state.selectedId === id
    let fallback: number | null = null
    if (wasSelected) {
      const list = visibleTasks.value
      const idx = list.findIndex((t) => t.id === id)
      fallback = list[idx + 1]?.id ?? list[idx - 1]?.id ?? null
    }
    if (state.undo?.taskId === id) clearUndo()
    clearUndoDelete()
    await api.deleteTask(id)
    if (wasSelected) state.selectedId = fallback
    await refresh()
    state.undoDelete = { taskId: id, title: before?.title ?? '这条任务' }
    undoDeleteTimer = window.setTimeout(() => {
      state.undoDelete = null
      undoDeleteTimer = undefined
    }, 8000)
  } catch (e) {
    state.error = String(e)
  }
}

export async function undoDeleteTask() {
  const pending = state.undoDelete
  if (!pending) return
  clearUndoDelete()
  try {
    await api.restoreTask(pending.taskId)
    await refresh()
    state.selectedId = pending.taskId
  } catch (e) {
    state.error = String(e)
  }
}

export function dismissUndoDelete() {
  clearUndoDelete()
}

export async function createList(name: string, color: string) {
  const id = await api.createList(name, color)
  await refresh()
  return id
}

export async function updateList(id: number, name: string, color: string) {
  await api.updateList(id, name, color)
  await refresh()
}

export async function deleteList(id: number) {
  await api.deleteList(id)
  if (state.filter.kind === 'list' && state.filter.listId === id) {
    state.filter = { kind: 'all' }
  }
  await refresh()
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
