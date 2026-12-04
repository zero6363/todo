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

/** 编辑面板的循环选项；按天/周/月/小时分组，并把当前规则补进列表 */
export function repeatOptions(current?: string) {
  const options: any[] = [
    { label: '不重复', value: '' },
    { label: '每天', value: 'daily' },
    { label: '工作日（周一至周五）', value: 'weekdays' },
    ...[2, 3, 4, 5, 6, 7, 10, 14, 30].map((n) => ({
      label: `每 ${n} 天`,
      value: `interval:${n}:day`
    }))
  ]
  const groups: any[] = [
    { type: 'group', label: '常用', children: options },
    {
      type: 'group',
      label: '按周',
      children: [
        ...WEEK.map((w, i) => ({ label: `每${w}`, value: `weekly:${i}` })),
        { label: '每两周', value: 'interval:2:week' }
      ]
    },
    {
      type: 'group',
      label: '按月',
      children: [
        { label: '每月（同日）', value: 'monthly' },
        { label: '每月 1 日', value: 'monthly:1' },
        { label: '每月 15 日', value: 'monthly:15' }
      ]
    },
    {
      type: 'group',
      label: '按小时 / 分钟',
      children: [
        { label: '每 15 分钟', value: 'interval:15:min' },
        { label: '每 30 分钟', value: 'interval:30:min' },
        { label: '每 1 小时', value: 'interval:1:hour' },
        { label: '每 2 小时', value: 'interval:2:hour' }
      ]
    }
  ]
  if (current && !groups.some((g) => g.children?.some((o: any) => o.value === current))) {
    groups.unshift({
      type: 'group',
      label: '当前',
      children: [{ label: repeatLabel(current), value: current }]
    })
  }
  return groups
}
