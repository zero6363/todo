/** 与 Rust crates/core/src/repeat.rs 的编码保持一致
 *  done: 前缀 = 按完成时间算；不带前缀 = 按日程算
 */

const WEEK = ['周一', '周二', '周三', '周四', '周五', '周六', '周日']

export function isDoneBased(rule: string | null | undefined): boolean {
  return !!rule && rule.startsWith('done:')
}

export function baseRule(rule: string | null | undefined): string {
  if (!rule) return ''
  return rule.startsWith('done:') ? rule.slice(5) : rule
}

export function repeatLabel(rule: string | null | undefined): string {
  if (!rule) return ''
  const done = isDoneBased(rule)
  const core = baseRule(rule)
  let text = ''
  if (core === 'daily') text = '每天'
  else if (core === 'weekdays') text = '工作日'
  else if (core.startsWith('weekly:')) {
    const n = Number(core.slice(7))
    text = WEEK[n] ? `每${WEEK[n]}` : '每周'
  } else if (core === 'weekly') text = '每周'
  else if (core.startsWith('monthly:')) text = `每月 ${Number(core.slice(8))} 日`
  else if (core === 'monthly') text = '每月'
  else if (core.startsWith('interval:')) {
    const [, n, unit] = core.split(':')
    const u = unit === 'week' ? '周' : unit === 'hour' ? '小时' : unit === 'min' ? '分钟' : '天'
    text = `每 ${n} ${u}`
  }
  if (!text) return ''
  return done ? `${text} · 完成算` : text
}

/** 编辑面板的循环选项；会把当前规则（比如解析出来的「每 45 分钟」）补进列表 */
export function repeatOptions(current?: string) {
  const opts = [
    { label: '不重复', value: '' },
    { label: '每天', value: 'daily' },
    { label: '工作日（周一至周五）', value: 'weekdays' }
  ]
  WEEK.forEach((w, i) => opts.push({ label: `每${w}`, value: `weekly:${i}` }))
  opts.push({ label: '每 15 分钟', value: 'interval:15:min' })
  opts.push({ label: '每 30 分钟', value: 'interval:30:min' })
  opts.push({ label: '每 1 小时', value: 'interval:1:hour' })
  opts.push({ label: '每 2 小时', value: 'interval:2:hour' })
  opts.push({ label: '每两周', value: 'interval:2:week' })
  opts.push({ label: '每月（同日）', value: 'monthly' })
  if (current && !opts.some((o) => o.value === current)) {
    opts.push({ label: repeatLabel(current), value: current })
  }
  return opts
}
