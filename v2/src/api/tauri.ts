import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { BackupInfo, Bootstrap, Parsed, Settings, Task, TaskPatch, TaskTiming } from './types'

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

export const tauriApi = {
  bootstrap: () => invoke<Bootstrap>('bootstrap'),
  parsePreview: (text: string) => invoke<Parsed>('parse_preview', { text }),
  parseSchedule: (text: string) => invoke<Parsed>('parse_schedule', { text }),
  addTask: (text: string, timing?: TaskTiming, listId?: number | null) =>
    invoke<number>('add_task', {
      text,
      dueDate: timing?.dueDate ?? null,
      dueTime: timing?.dueTime ?? null,
      listId: listId ?? null
    }),
  updateTask: (patch: TaskPatch) => invoke<void>('update_task', { patch }),
  toggleTask: (id: number, done: boolean) => invoke<void>('toggle_task', { id, done }),
  deleteTask: (id: number) => invoke<void>('delete_task', { id }),
  restoreTask: (id: number) => invoke<void>('restore_task', { id }),
  createList: (name: string, color: string) => invoke<number>('create_list', { name, color }),
  updateList: (id: number, name: string, color: string) =>
    invoke<void>('update_list', { id, name, color }),
  deleteList: (id: number) => invoke<void>('delete_list', { id }),
  snoozeTask: (id: number, minutes: number) => invoke<void>('snooze_task', { id, minutes }),
  rescheduleTask: (id: number, date: string | null, time: string | null) =>
    invoke<void>('reschedule_task', { id, date, time }),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  getAutostart: () => invoke<boolean>('get_autostart'),
  setAutostart: (enabled: boolean) => invoke<void>('set_autostart', { enabled }),
  openDataDir: () => invoke<void>('open_data_dir'),
  backupDatabase: () => invoke<string>('backup_database'),
  listBackups: () => invoke<BackupInfo[]>('list_backups'),
  restoreBackup: (path: string) => invoke<void>('restore_backup', { path }),
  exportDatabase: () => invoke<string>('export_database'),
  pendingReminders: () => invoke<Task[]>('pending_reminders'),
  async onReminder(cb: (list: Task[]) => void): Promise<UnlistenFn> {
    return listen<Task[]>('reminder', (e) => cb(e.payload))
  }
}
