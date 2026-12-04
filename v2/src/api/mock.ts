/**
 * 浏览器预览用的内存实现。只在没有 Tauri 内核时启用（`npm run dev` 直接开网页）。
 * 解析只是 Rust 解析器的近似，够看清浮层 chip 的效果；真实行为以 Rust 为准。
 */
import type { Bootstrap, Parsed, Settings, Task, TaskList, TaskPatch, TaskTiming } from './types'
import { addDays, hm, ymd } from '@/lib/date'

const today = () => ymd(new Date())

let seq = 100
const lists: TaskList[] = [
  { id: 1, name: '收集箱', color: '#6B7D7C', sortOrder: 0 },
  { id: 2, name: '工作', color: '#6B7D7C', sortOrder: 1 },
  { id: 3, name: '生活', color: '#6B7D7C', sortOrder: 2 }
]

let settings: Settings = {
  nagOn: true,
  nagEvery: 30,
  snoozeSet: [10, 30, 60],
  defaultRemind: 15,
  defaultClock: '14:00',
  morningClock: '08:00',
  accent: 'teal',
  startView: 'all'
}

function mk(p: Partial<Task>): Task {
  const t = today()
  return {
    id: ++seq,
    listId: 1,
    listName: '收集箱',
    title: '',
    notes: '',
    dueDate: t,
    dueTime: null,
    remindOffset: null,
    remindAt: null,
    reminded: false,
    nagAt: null,
    priority: 0,
    completed: false,
    completedAt: null,
    createdAt: `${t} 08:00:00`,
    updatedAt: `${t} 08:00:00`,
    deferCount: 0,
    origDueDate: null,
    repeatRule: null,
    repeatDoneCount: 0,
    repeatLastDoneAt: null,
    snoozeUntil: null,
    ...p
  }
}

function withRemind(t: Task): Task {
  if (!t.completed && t.snoozeUntil) return { ...t, remindAt: t.snoozeUntil }
  if (!t.dueDate || t.remindOffset === null) return { ...t, remindAt: null }
  const time = t.dueTime || settings.defaultClock
  const due = new Date(`${t.dueDate}T${time}:00`)
  const at = new Date(due.getTime() - t.remindOffset * 60000)
  return { ...t, remindAt: `${ymd(at)} ${hm(at)}:00` }
}

/** 没写钟点：补默认钟点；今天这个点已过就顺延到明天（与 Rust 侧同一规则） */
function settleClock(p: Parsed): Parsed {
  if (p.dueTime) return p
  const sm = p.repeatRule?.match(/^interval:(\d+):(min|hour)$/)
  if (sm) {
    const mins = Number(sm[1]) * (sm[2] === 'hour' ? 60 : 1)
    const at = new Date(Date.now() + mins * 60000)
    return { ...p, dueDate: ymd(at), dueTime: hm(at), defaulted: false }
  }
  const now = new Date()
  const clock = settings.defaultClock
  const [hh, mm] = clock.split(':').map(Number)
  const base = p.dueDate ? new Date(`${p.dueDate}T00:00:00`) : new Date(now.getFullYear(), now.getMonth(), now.getDate())
  const due = new Date(base.getFullYear(), base.getMonth(), base.getDate(), hh, mm, 0, 0)
  let date = ymd(base)
  if (date === today() && due.getTime() < now.getTime()) date = addDays(date, 1)
  return { ...p, dueDate: date, dueTime: clock, defaulted: true }
}

function defaultOffset(p: Parsed): number | null {
  if (settings.defaultRemind < 0) return null
  if (!p.dueTime) return null
  if (p.repeatRule?.match(/^interval:\d+:(min|hour)$/)) return 0
  if (!p.defaulted) return settings.defaultRemind
  const due = new Date(`${p.dueDate}T${p.dueTime}:00`).getTime()
  return due - settings.defaultRemind * 60000 <= Date.now() ? 0 : settings.defaultRemind
}

const tasks: Task[] = [
  mk({ title: '交房租', dueDate: addDays(today(), -1), dueTime: '20:00', remindOffset: 30, priority: 3 }),
  mk({ id: ++seq, title: '晨间日记', dueTime: '08:30', completed: true, completedAt: `${today()} 08:41:00`, priority: 0 }),
  mk({ id: ++seq, title: '站会同步进度', dueTime: '09:30', priority: 0, listId: 2, listName: '工作' }),
  mk({ id: ++seq, title: '把 v2 骨架跑通', dueTime: '10:30', priority: 3, listId: 2, listName: '工作', notes: 'Rust 侧先 cargo test，前端再对一遍视觉' }),
  mk({ id: ++seq, title: '回复设计评审的两封邮件', dueTime: '11:00', priority: 2, listId: 2, listName: '工作', remindOffset: 15 }),
  mk({ id: ++seq, title: '评审 UI 风格稿', dueTime: '14:00', priority: 2, listId: 2, listName: '工作', remindOffset: 15 }),
  mk({ id: ++seq, title: '写周报', dueTime: '16:00', priority: 1, listId: 2, listName: '工作', repeatRule: 'done:weekly:4' }),
  mk({ id: ++seq, title: '买咖啡豆', dueTime: '17:30', listId: 3, listName: '生活' }),
  mk({ id: ++seq, title: '健身 · 推日', dueTime: '19:00', repeatRule: 'weekly:0', listId: 3, listName: '生活' }),
  mk({ id: ++seq, title: '整理下载目录里的安装包', dueDate: null, dueTime: null })
].map(withRemind)

function ensureBootstrap(): Bootstrap {
  return {
    tasks: tasks.filter((t) => !deleted.has(t.id)).map((t) => ({ ...t })),
    lists: lists.map((l) => ({ ...l })),
    settings: { ...settings, snoozeSet: [...settings.snoozeSet] },
    dbPath: '（浏览器预览 · 未连接 SQLite）'
  }
}

const deleted = new Set<number>()

/* ── 迷你解析（仅预览） ───────────────────────────────── */
const CN: Record<string, number> = { 零: 0, 一: 1, 两: 2, 二: 2, 三: 3, 四: 4, 五: 5, 六: 6, 七: 7, 八: 8, 九: 9 }

function num(s: string | undefined): number | null {
  if (!s) return null
  if (/^\d+$/.test(s)) return Number(s)
  if (s === '十') return 10
  if (s.includes('十')) {
    const [a, b] = s.split('十')
    return (a ? CN[a] ?? 0 : 1) * 10 + (b ? CN[b] ?? 0 : 0)
  }
  return s.length === 1 ? CN[s] ?? null : null
}

export function mockParse(text: string, settle = true): Parsed {
  let rest = text.trim()
  const out: Parsed = {
    title: rest, dueDate: null, dueTime: null, priority: 0,
    repeatRule: null, repeatLabel: '', summary: '', matched: '', defaulted: false
  }
  if (!rest) return out
  const eat = (m: RegExpMatchArray | null) => {
    if (!m || m.index === undefined) return
    rest = (rest.slice(0, m.index) + ' ' + rest.slice(m.index + m[0].length)).replace(/\s+/g, ' ').trim()
  }

  const pm = rest.match(/(!{1,3})/)
  if (pm) {
    out.priority = pm[1].length
    eat(pm)
  }

  const rm = rest.match(/每\s*(?:隔)?\s*([0-9一二两三四五六七八九十]{0,2})\s*个?\s*(分钟|分|小时|钟头|天|日|周|星期|礼拜|月)\s*(?:([一二三四五六日天])\s*)?/)
  if (rm) {
    const n = num(rm[1]) ?? 1
    const wd = rm[3] ? '一二三四五六日'.indexOf(rm[3].replace('天', '日')) : -1
    if (rm[2] === '分钟' || rm[2] === '分') out.repeatRule = `interval:${Math.max(1, n)}:min`
    else if (rm[2] === '小时' || rm[2] === '钟头') out.repeatRule = `interval:${Math.max(1, n)}:hour`
    else if (rm[2] === '月') out.repeatRule = 'monthly'
    else if ('周星期礼拜'.includes(rm[2])) out.repeatRule = wd >= 0 ? `weekly:${wd}` : n > 1 ? `interval:${n}:week` : 'weekly'
    else out.repeatRule = n > 1 ? `interval:${n}:day` : 'daily'
    out.repeatLabel = out.repeatRule.startsWith('weekly:')
      ? `每周${'一二三四五六日'[Number(out.repeatRule.slice(7))]}`
      : out.repeatRule === 'daily' ? '每天' : ''
    eat(rm)
  }

  const now = new Date()
  const rel = rest.match(/(\d{1,3}|半|[一二两三四五六七八九十]{1,3})\s*个?\s*(分钟|分|小时|钟头|天|日|周|星期)\s*(?:之?后|以后|过后)/)
  if (rel) {
    const v = rel[1] === '半' ? 0.5 : num(rel[1]) ?? 0
    const unit = rel[2]
    const mins = Math.max(1, Math.round(v * (unit.includes('分') ? 1 : unit.includes('小时') || unit === '钟头' ? 60 : unit === '天' || unit === '日' ? 1440 : 10080)))
    const at = new Date(now.getTime() + mins * 60000)
    out.dueDate = ymd(at)
    out.dueTime = hm(at)
    out.matched = `${rel[0]}`
    eat(rel)
  } else {
    const tm = rest.match(/(凌晨|清晨|早上|上午|中午|下午|傍晚|晚上|夜里|今晚|明晚|明早)?\s*(\d{1,2}|[一二两三四五六七八九十]{1,3})\s*[:：点时]\s*(\d{2}|[一二三四五六七八九十]{1,3})?\s*(半|一刻|三刻)?/)
    let period: string | undefined
    if (tm) {
      period = tm[1]
      let h = num(tm[2]) ?? 0
      let m = num(tm[3]) ?? 0
      if (tm[4] === '半') m = 30
      else if (tm[4] === '一刻') m = 15
      else if (tm[4] === '三刻') m = 45
      if (['下午', '傍晚', '晚上', '夜里', '今晚', '明晚'].includes(period || '') && h < 12) h += 12
      if (period === '中午' && h <= 2) h += 12
      if ((period === '凌晨' || period === '清晨') && h === 12) h = 0
      out.dueTime = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`
      eat(tm)
    }
    const dm = rest.match(/(大后天|后天|明天|明日|今天|今日)|(?:(下)?(?:周|星期|礼拜)([一二三四五六日天]))|(\d{4})[-/.年](\d{1,2})[-/.月](\d{1,2})|(\d{1,2})[月/.-](\d{1,2})/)
    if (dm) {
      const t = today()
      if (dm[1]) out.dueDate = addDays(t, { 今天: 0, 今日: 0, 明天: 1, 明日: 1, 后天: 2, 大后天: 3 }[dm[1]] ?? 0)
      else if (dm[3]) {
        const target = '一二三四五六日'.indexOf(dm[3].replace('天', '日'))
        const idx = (new Date().getDay() + 6) % 7
        out.dueDate = addDays(t, dm[2] ? 7 - idx + target : (target + 7 - idx) % 7)
      } else if (dm[4]) out.dueDate = `${dm[4]}-${String(dm[5]).padStart(2, '0')}-${String(dm[6]).padStart(2, '0')}`
      else if (dm[7]) out.dueDate = `${now.getFullYear()}-${String(dm[7]).padStart(2, '0')}-${String(dm[8]).padStart(2, '0')}`
      eat(dm)
    }
    if (out.dueTime && !out.dueDate) {
      const [h, m] = out.dueTime.split(':').map(Number)
      const past = h * 60 + m <= now.getHours() * 60 + now.getMinutes()
      out.dueDate = addDays(today(), past ? 1 : 0)
    }
    if (period === '明早' || period === '明晚') out.dueDate = addDays(today(), 1)
    if (period === '今晚') out.dueDate = today()
    if (out.repeatRule && !out.dueDate) out.dueDate = today()
  }

  out.title = rest.replace(/^[\s，,、;；:：-]+|[\s，,、;；:：-]+$/g, '') || text.trim()
  out.matched = [out.dueDate, out.dueTime].filter(Boolean).join(' ')
  out.summary = out.matched
  return settle ? settleClock(out) : out
}

/* ── 同签名 API ───────────────────────────────────────── */
const wait = (ms = 30) => new Promise((r) => setTimeout(r, ms))

export const mockApi = {
  async bootstrap(): Promise<Bootstrap> {
    await wait()
    return ensureBootstrap()
  },
  async parsePreview(text: string): Promise<Parsed> {
    await wait(10)
    return mockParse(text)
  },
  async parseSchedule(text: string): Promise<Parsed> {
    await wait(10)
    return mockParse(text, false)
  },
  async addTask(text: string, timing?: TaskTiming, listId?: number | null): Promise<number> {
    await wait()
    const p = mockParse(text)
    if (timing?.dueDate) p.dueDate = timing.dueDate
    if (timing?.dueTime) p.dueTime = timing.dueTime
    if (timing?.dueDate || timing?.dueTime) p.defaulted = false
    const list = lists.find((x) => x.id === listId) ?? lists[0]
    const t = withRemind(
      mk({
        title: p.title,
        dueDate: p.dueDate,
        dueTime: p.dueTime,
        priority: p.priority,
        repeatRule: p.repeatRule,
        remindOffset: defaultOffset(p),
        listId: list.id,
        listName: list.name
      })
    )
    tasks.unshift(t)
    return t.id
  },
  async updateTask(patch: TaskPatch): Promise<void> {
    await wait()
    const t = tasks.find((x) => x.id === patch.id)
    if (!t) return
    const timingChanged =
      patch.dueDate !== undefined || patch.dueTime !== undefined || patch.remindOffset !== undefined
    if (patch.title !== undefined) t.title = patch.title
    if (patch.notes !== undefined) t.notes = patch.notes
    if (patch.dueDate !== undefined) t.dueDate = patch.dueDate
    if (patch.dueTime !== undefined) t.dueTime = patch.dueTime
    if (patch.priority !== undefined) t.priority = patch.priority
    if (patch.repeatRule !== undefined) t.repeatRule = patch.repeatRule
    if (patch.remindOffset !== undefined) t.remindOffset = patch.remindOffset
    if (timingChanged) t.snoozeUntil = null
    if (patch.listId !== undefined) {
      const l = lists.find((x) => x.id === patch.listId)
      t.listId = l?.id ?? null
      t.listName = l?.name ?? '收集箱'
    }
    Object.assign(t, withRemind(t))
  },
  async toggleTask(id: number, done: boolean): Promise<void> {
    await wait()
    const t = tasks.find((x) => x.id === id)
    if (!t) return
    const wasCompleted = t.completed
    t.completed = done
    t.completedAt = done ? `${today()} ${hm(new Date())}:00` : null
    if (done && !wasCompleted && t.repeatRule) {
      t.repeatDoneCount += 1
      t.repeatLastDoneAt = t.completedAt
    }
    if (!done) Object.assign(t, withRemind(t))
  },
  async deleteTask(id: number): Promise<void> {
    await wait()
    deleted.add(id)
  },
  async restoreTask(id: number): Promise<void> {
    await wait()
    deleted.delete(id)
  },
  async createList(name: string, color: string): Promise<number> {
    await wait()
    const id = Math.max(0, ...lists.map((l) => l.id)) + 1
    lists.push({ id, name, color, sortOrder: lists.length })
    return id
  },
  async updateList(id: number, name: string, color: string): Promise<void> {
    await wait()
    const l = lists.find((x) => x.id === id)
    if (l) {
      l.name = name
      l.color = color
      tasks.forEach((t) => {
        if (t.listId === id) t.listName = name
      })
    }
  },
  async deleteList(id: number): Promise<void> {
    await wait()
    if (lists.length <= 1) return
    const fallback = lists.find((x) => x.id !== id)
    if (!fallback) return
    tasks.forEach((t) => {
      if (t.listId === id) {
        t.listId = fallback.id
        t.listName = fallback.name
      }
    })
    const i = lists.findIndex((x) => x.id === id)
    if (i >= 0) lists.splice(i, 1)
  },
  async snoozeTask(id: number, minutes: number): Promise<void> {
    await wait()
    const t = tasks.find((x) => x.id === id)
    if (!t || t.completed) return
    const at = new Date(Date.now() + minutes * 60000)
    const stamp = `${ymd(at)} ${hm(at)}:00`
    t.remindAt = stamp
    t.snoozeUntil = stamp
    t.reminded = false
    t.nagAt = null
  },
  async rescheduleTask(id: number, date: string | null, time: string | null): Promise<void> {
    await wait()
    const t = tasks.find((x) => x.id === id)
    if (!t) return
    if (!t.deferCount) t.origDueDate = t.dueDate
    t.dueDate = date
    t.dueTime = time
    t.snoozeUntil = null
    t.deferCount += 1
    t.remindOffset = t.remindOffset ?? 0
    Object.assign(t, withRemind(t))
  },
  async saveSettings(s: Settings): Promise<void> {
    await wait()
    settings = { ...s, snoozeSet: [...s.snoozeSet] }
    tasks.forEach((t) => Object.assign(t, withRemind(t)))
  },
  async getAutostart(): Promise<boolean> {
    await wait(10)
    return false
  },
  async setAutostart(_enabled: boolean): Promise<void> {
    await wait(10)
  },
  async openDataDir(): Promise<void> {
    await wait(10)
  },
  async backupDatabase(): Promise<string> {
    await wait(30)
    return '（浏览器预览 · 未连接 SQLite，无法备份）'
  },
  async listBackups(): Promise<import('./types').BackupInfo[]> {
    await wait(10)
    return []
  },
  async restoreBackup(_path: string): Promise<void> {
    await wait(10)
  },
  async exportDatabase(): Promise<string> {
    await wait(10)
    return '（浏览器预览 · 未连接 SQLite，无法导出）'
  },
  async pendingReminders(): Promise<Task[]> {
    await wait()
    return []
  },
  async onReminder(_cb: (list: Task[]) => void) {
    return () => {}
  }
}

/** 演示用：取一条未完成任务，装成提醒 */
export function demoReminder(): Task | null {
  const t = tasks.find((x) => !x.completed && x.dueTime)
  if (!t) return null
  return { ...t, reminded: true }
}

/** 演示用：多条，给独立提醒窗看叠加效果 */
export function demoReminders(n = 3): Task[] {
  return tasks
    .filter((x) => !x.completed && x.dueTime)
    .slice(0, n)
    .map((t) => ({ ...t, reminded: true }))
}
