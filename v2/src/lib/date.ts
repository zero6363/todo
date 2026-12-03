export const pad = (n: number) => String(n).padStart(2, '0')

export function ymd(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

export function hm(d: Date): string {
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`
}

export function toDate(s: string): Date {
  const [y, m, d] = s.split('-').map(Number)
  return new Date(y, (m || 1) - 1, d || 1)
}

export function addDays(s: string, n: number): string {
  const d = toDate(s)
  d.setDate(d.getDate() + n)
  return ymd(d)
}

/** b - a，按自然日算 */
export function diffDays(a: string, b: string): number {
  const ms = toDate(b).getTime() - toDate(a).getTime()
  return Math.round(ms / 86400000)
}

export function humanDate(s: string | null, now = new Date()): string {
  if (!s) return ''
  const d = diffDays(ymd(now), s)
  if (d === 0) return '今天'
  if (d === 1) return '明天'
  if (d === 2) return '后天'
  if (d === -1) return '昨天'
  const dt = toDate(s)
  if (dt.getFullYear() === now.getFullYear()) return `${dt.getMonth() + 1}月${dt.getDate()}日`
  return `${dt.getFullYear()}年${dt.getMonth() + 1}月${dt.getDate()}日`
}

export function weekdayLabel(s: string): string {
  const w = ['周日', '周一', '周二', '周三', '周四', '周五', '周六']
  return w[toDate(s).getDay()] ?? ''
}

/** 逾期多久：刚刚 / 12 分钟 / 3 小时 / 2 天 */
export function elapsedText(from: string, now = new Date()): string {
  const t = new Date(from.replace(' ', 'T'))
  const mins = Math.max(0, Math.floor((now.getTime() - t.getTime()) / 60000))
  if (mins < 1) return '刚刚'
  if (mins < 60) return `${mins} 分钟`
  const hours = Math.floor(mins / 60)
  if (hours < 24) return `${hours} 小时`
  return `${Math.floor(hours / 24)} 天`
}

export function dueStamp(date: string | null, time: string | null, now = new Date()): string {
  if (!date) return '未排时间'
  const head = humanDate(date, now)
  return time ? `${head} ${time}` : head
}

/** "2026-12-03 14:00:00" 这类后端时间戳 → 本地 Date */
export function parseStamp(s: string): Date {
  return new Date(s.replace(' ', 'T'))
}
