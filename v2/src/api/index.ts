import { isTauri, tauriApi } from './tauri'
import { mockApi } from './mock'
import type { Parsed, Settings, Task, TaskPatch, TaskTiming } from './types'

export const api = isTauri ? tauriApi : mockApi

export type Api = {
  bootstrap: () => Promise<import('./types').Bootstrap>
  parsePreview: (text: string) => Promise<Parsed>
  parseSchedule: (text: string) => Promise<Parsed>
  addTask: (text: string, timing?: TaskTiming) => Promise<number>
  updateTask: (patch: TaskPatch) => Promise<void>
  toggleTask: (id: number, done: boolean) => Promise<void>
  deleteTask: (id: number) => Promise<void>
  snoozeTask: (id: number, minutes: number) => Promise<void>
  rescheduleTask: (id: number, date: string | null, time: string | null) => Promise<void>
  saveSettings: (s: Settings) => Promise<void>
  getAutostart: () => Promise<boolean>
  setAutostart: (enabled: boolean) => Promise<void>
  openDataDir: () => Promise<void>
  backupDatabase: () => Promise<string>
  pendingReminders: () => Promise<Task[]>
  onReminder: (cb: (list: Task[]) => void) => Promise<() => void>
}

export { isTauri }
