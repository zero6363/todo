/** 与 Rust 侧 serde(camelCase) 一一对应的类型定义 */

export interface Task {
  id: number
  listId: number | null
  listName: string
  title: string
  notes: string
  dueDate: string | null
  dueTime: string | null
  remindOffset: number | null
  remindAt: string | null
  reminded: boolean
  nagAt: string | null
  priority: number
  completed: boolean
  completedAt: string | null
  createdAt: string
  updatedAt: string
  deferCount: number
  origDueDate: string | null
  repeatRule: string | null
  /** 这条循环任务累计完成次数 */
  repeatDoneCount: number
  /** 最近一次完成时间 */
  repeatLastDoneAt: string | null
  /** 点“稍后提醒”后的下一次提醒时间；只覆盖显示和逾期判断 */
  snoozeUntil: string | null
}

export interface TaskList {
  id: number
  name: string
  color: string
  sortOrder: number
}

export interface Settings {
  nagOn: boolean
  nagEvery: number
  snoozeSet: number[]
  defaultRemind: number
  defaultClock: string
  morningClock: string
  accent: string
  /** 启动时先打开的视图：all / today */
  startView: 'all' | 'today'
}

export interface Bootstrap {
  tasks: Task[]
  lists: TaskList[]
  settings: Settings
  dbPath: string
}

export interface Parsed {
  title: string
  dueDate: string | null
  dueTime: string | null
  priority: number
  repeatRule: string | null
  repeatLabel: string
  summary: string
  matched: string
  /** 没写钟点，日期/时间是按「默认钟点」补的 */
  defaulted: boolean
}

/** 手动指定的日期/时间，优先于输入框里的文字解析 */
export interface TaskTiming {
  dueDate: string | null
  dueTime: string | null
}

export interface BackupInfo {
  path: string
  name: string
  size: number
  modified: string
}

export interface TaskPatch {
  id: number
  title?: string
  notes?: string
  dueDate?: string | null
  dueTime?: string | null
  priority?: number
  listId?: number | null
  repeatRule?: string | null
  remindOffset?: number | null
}
