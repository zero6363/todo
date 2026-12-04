import { isTauri, tauriApi } from './tauri'
import { mockApi } from './mock'
import type { BackupInfo, Parsed, Settings, Task, TaskPatch, TaskTiming } from './types'

export const api = isTauri ? tauriApi : mockApi

export type Api = {
  bootstrap: () => Promise<import('./types').Bootstrap>
  parsePreview: (text: string) => Promise<Parsed>
  parseSchedule: (text: string) => Promise<Parsed>
  addTask: (text: string, timing?: TaskTiming, listId?: number | null) => Promise<number>
  updateTask: (patch: TaskPatch) => Promise<void>
  toggleTask: (id: number, done: boolean) => Promise<void>
  deleteTask: (id: number) => Promise<void>
  restoreTask: (id: number) => Promise<void>
  createList: (name: string, color: string) => Promise<number>
  updateList: (id: number, name: string, color: string) => Promise<void>
  deleteList: (id: number) => Promise<void>
  snoozeTask: (id: number, minutes: number) => Promise<void>
  rescheduleTask: (id: number, date: string | null, time: string | null) => Promise<void>
  saveSettings: (s: Settings) => Promise<void>
  getAutostart: () => Promise<boolean>
  setAutostart: (enabled: boolean) => Promise<void>
  openDataDir: () => Promise<void>
  backupDatabase: () => Promise<string>
  listBackups: () => Promise<BackupInfo[]>
  restoreBackup: (path: string) => Promise<void>
  exportDatabase: () => Promise<string>
  pendingReminders: () => Promise<Task[]>
  onReminder: (cb: (list: Task[]) => void) => Promise<() => void>
}

export { isTauri }
