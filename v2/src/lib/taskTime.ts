import type { Task } from '@/api/types'

/** 这条任务在列表里应该展示的日期/时间。
 *  用户点过“稍后提醒”后，当前这一轮以 snoozeUntil 为准；
 *  已完成任务仍展示原定时间，方便回看。 */
export function effectiveDate(t: Task): string | null {
  if (!t.completed && t.snoozeUntil) {
    const m = /^(\d{4}-\d{2}-\d{2})[ T]/.exec(t.snoozeUntil)
    if (m) return m[1]
  }
  return t.dueDate
}

export function effectiveTime(t: Task): string | null {
  if (!t.completed && t.snoozeUntil) {
    const m = /[ T](\d{2}:\d{2})/.exec(t.snoozeUntil)
    if (m) return m[1]
  }
  return t.dueTime
}

/** 用于逾期判断的毫秒时间戳；全天任务按 23:59 算。 */
export function effectiveAt(t: Task): number | null {
  const date = effectiveDate(t)
  if (!date) return null
  const time = effectiveTime(t) || '23:59'
  return new Date(`${date}T${time}:00`).getTime()
}

export function isSnoozed(t: Task): boolean {
  return !t.completed && !!t.snoozeUntil
}
