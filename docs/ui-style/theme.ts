/**
 * 轻待办 v2 · 主题 token（Naive UI）
 *
 * 这份文件和 docs/ui-style/prototype.html 是同一套数值：
 * 原型里调一个色，这里同步改一行；反过来也一样。
 *
 * 用法：
 *   import { darkTheme } from 'naive-ui'
 *   import { buildTheme } from './theme'
 *
 *   const theme = computed(() => buildTheme(accent.value, dark.value))
 *
 *   <n-config-provider :theme="dark ? darkTheme : null" :theme-overrides="theme.overrides">
 *     <div class="app-root" :style="theme.cssVars"> ... </div>
 *   </n-config-provider>
 *
 *   .app-root { background: var(--page); color: var(--ink-1); }
 *
 * 两条硬规则（改之前先读）：
 *   1. accent 只出现在「主按钮」「现在时刻标记」「浮层单选选中态」三处，别扩散到导航、图标、清单圆点。
 *   2. 浅色大面积底色不用纯白，中性阶带一点点同族染色。
 *
 * 深色模式：产品已明确不做（2026-12-03）。下面的 dark* 数值仅留档，
 * 标了 @deprecated，不要为它写样式；真要启用再统一接一遍。
 */
import type { GlobalThemeOverrides } from 'naive-ui'

/* ── 字体 ────────────────────────────────────────────────────── */
/** 正文：Windows 自带，不打包字体；Segoe UI Variable 在 Win11 上是可变字重 */
export const FONT_SANS =
  '"Segoe UI Variable Text","Segoe UI","Microsoft YaHei UI","Microsoft YaHei",system-ui,sans-serif'
/** 数字/时间：Bahnschrift 是 Win10 自带的 DIN 风格等宽数字，表格里对齐得很好看 */
export const FONT_NUM = 'Bahnschrift,"Segoe UI Variable Display","Segoe UI",sans-serif'

/* ── 几何 ────────────────────────────────────────────────────── */
/** 圆角四档：行 / 控件 / 浮层 / 胶囊。不要全局一个值。 */
export const RADIUS = {
  row: 8,      // 列表行、可点区域
  control: 6,  // 按钮、输入框、下拉
  panel: 12,   // 提醒卡片、浮层
  chip: 4,     // 语义胶囊、路径块
  pill: 999    // 标签、开关
} as const

/** 间距阶梯，8 的倍数为主，4 用于行内 */
export const SPACE = { xs: 4, sm: 8, md: 12, lg: 16, xl: 20, xxl: 24, gutter: 32 } as const

/** 布局尺寸 */
export const LAYOUT = {
  titleBar: 38,      // 自定义标题栏（无边框窗口）
  detailPanel: 364,  // 详情面板
  rail: 236,         // 左侧导航
  rowHeight: 58,     // 列表行高
  spineX: 76,        // 时间脊柱在列表内的 x
  titleX: 92         // 任务标题起排 x
} as const

/* ── 语义色（只表状态，不当身份色用）───────────────────────────── */
export const SEMANTIC = {
  light: {
    down: '#C0453C',   // 逾期 / 高优先级
    warn: '#B77A16',   // 中优先级
    ok: '#2F7A55',
    info: '#2C7A8C'
  },
  dark: {
    down: '#F07C93',
    warn: '#E8A33D',
    ok: '#5FBF8E',
    info: '#6FC0CF'
  }
} as const

/* ── 三套强调色 ──────────────────────────────────────────────── */
export type AccentKey = 'teal' | 'indigo' | 'ink'

export interface AccentPalette {
  name: string
  /** 浅色 */
  light: string
  hover: string
  pressed: string
  soft: string
  page: string
  bg: string
  panel2: string
  /** 中性阶的染色基底，"r,g,b"，用于 rgba() 拼发丝线 */
  rgb: string

  /* ↓ 以下深色数值 @deprecated：v2 不做深色，留档备查 */
  /** @deprecated */
  dark: string
  /** @deprecated */
  softDark: string
  /** @deprecated */
  onDark: string
  /** @deprecated */
  darkPage: string
  /** @deprecated */
  darkBg: string
  /** @deprecated */
  darkPanel2: string
}

export const ACCENTS: Record<AccentKey, AccentPalette> = {
  teal: {
    name: '青',
    light: '#176C6B', hover: '#1C8382', pressed: '#125857', soft: 'rgba(23,108,107,.10)',
    page: '#EDF1F0', bg: '#FAFCFB', panel2: '#F2F6F5', rgb: '16,38,38',
    dark: '#2FD3C5', softDark: 'rgba(47,211,197,.14)', onDark: '#06201E',
    darkPage: '#0F1716', darkBg: '#16201E', darkPanel2: '#1E2A28'
  },
  indigo: {
    name: '靛',
    light: '#4A46C9', hover: '#5E5AD8', pressed: '#3B37A6', soft: 'rgba(74,70,201,.10)',
    page: '#EEEFF5', bg: '#FBFBFE', panel2: '#F2F2F9', rgb: '26,26,64',
    dark: '#7B77F0', softDark: 'rgba(123,119,240,.16)', onDark: '#0B0A1E',
    darkPage: '#121420', darkBg: '#16172A', darkPanel2: '#1F2038'
  },
  ink: {
    name: '墨',
    light: '#2B3039', hover: '#3A414D', pressed: '#1F242B', soft: 'rgba(43,48,57,.09)',
    page: '#F1F2F1', bg: '#FCFCFB', panel2: '#F4F4F2', rgb: '32,34,38',
    dark: '#8E96A3', softDark: 'rgba(142,150,163,.16)', onDark: '#0F1216',
    darkPage: '#121412', darkBg: '#191A1C', darkPanel2: '#232529'
  }
}

/* ── 文字与浮层阴影 ──────────────────────────────────────────── */
const INK = {
  light: { 1: '#0F2322', 2: '#3A4B4A', 3: '#6B7D7C' },
  dark: { 1: '#EAF2F0', 2: '#B7C7C3', 3: '#8CA09B' }
} as const

/** 三层有色阴影，别用单层纯黑 */
export const SHADOW_FLOAT = {
  light:
    '0 1px 2px rgba(15,35,34,.06), 0 10px 28px -8px rgba(15,35,34,.14), 0 32px 64px -32px rgba(15,35,34,.16)',
  dark:
    '0 1px 2px rgba(0,0,0,.4), 0 12px 30px -10px rgba(0,0,0,.6), inset 0 1px 0 rgba(255,255,255,.06)'
} as const

/* ── 产出：CSS 变量 ──────────────────────────────────────────── */
export type CssVars = Record<`--${string}`, string>

export function cssVars(accent: AccentKey = 'teal', dark = false): CssVars {
  const a = ACCENTS[accent]
  const ink = dark ? INK.dark : INK.light
  const s = dark ? SEMANTIC.dark : SEMANTIC.light

  return {
    '--page': dark ? a.darkPage : a.page,
    '--bg': dark ? a.darkBg : a.bg,
    '--panel-2': dark ? a.darkPanel2 : a.panel2,
    '--hover': dark ? 'rgba(255,255,255,.05)' : `rgba(${a.rgb},.045)`,
    '--border': dark ? 'rgba(255,255,255,.10)' : `rgba(${a.rgb},.12)`,
    '--hair': dark ? 'rgba(255,255,255,.075)' : `rgba(${a.rgb},.07)`,
    '--hair-2': dark ? 'rgba(255,255,255,.11)' : `rgba(${a.rgb},.10)`,
    '--tick': dark ? 'rgba(255,255,255,.20)' : `rgba(${a.rgb},.16)`,
    '--ink-1': ink[1],
    '--ink-2': ink[2],
    '--ink-3': ink[3],
    '--accent': dark ? a.dark : a.light,
    '--accent-hover': dark ? a.dark : a.hover,
    '--accent-pressed': dark ? a.dark : a.pressed,
    '--accent-ink': dark ? a.onDark : '#FFFFFF',
    '--accent-soft': dark ? a.softDark : a.soft,
    '--down': s.down,
    '--warn': s.warn,
    '--ok': s.ok,
    '--info': s.info,
    '--shadow-float': dark ? SHADOW_FLOAT.dark : SHADOW_FLOAT.light,
    '--font-sans': FONT_SANS,
    '--font-num': FONT_NUM,
    '--r-row': `${RADIUS.row}px`,
    '--r-control': `${RADIUS.control}px`,
    '--r-panel': `${RADIUS.panel}px`,
    '--r-chip': `${RADIUS.chip}px`
  }
}

/* ── 产出：Naive UI themeOverrides ───────────────────────────── */
export function themeOverrides(accent: AccentKey = 'teal', dark = false): GlobalThemeOverrides {
  const a = ACCENTS[accent]
  const ink = dark ? INK.dark : INK.light
  const primary = dark ? a.dark : a.light
  const surface = dark ? a.darkBg : a.bg
  const raised = dark ? a.darkPanel2 : a.bg

  return {
    common: {
      fontFamily: FONT_SANS,
      fontFamilyMono: FONT_NUM,
      fontSize: '14px',
      fontSizeSmall: '12.5px',
      borderRadius: `${RADIUS.control}px`,
      borderRadiusSmall: `${RADIUS.chip}px`,

      primaryColor: primary,
      primaryColorHover: dark ? primary : a.hover,
      primaryColorPressed: dark ? primary : a.pressed,
      primaryColorSuppl: primary,

      textColorBase: ink[1],
      textColor1: ink[1],
      textColor2: ink[2],
      textColor3: ink[3],

      bodyColor: surface,
      cardColor: surface,
      modalColor: surface,
      popoverColor: raised,
      inputColor: raised,

      borderColor: dark ? 'rgba(255,255,255,.12)' : `rgba(${a.rgb},.14)`,
      dividerColor: dark ? 'rgba(255,255,255,.08)' : `rgba(${a.rgb},.08)`,
      hoverColor: dark ? 'rgba(255,255,255,.05)' : `rgba(${a.rgb},.045)`,
      pressedColor: dark ? 'rgba(255,255,255,.08)' : `rgba(${a.rgb},.07)`,

      errorColor: SEMANTIC.light.down,
      errorColorHover: dark ? '#F58CA1' : '#A93A32',
      errorColorPressed: dark ? '#D96B81' : '#8F3029',
      warningColor: SEMANTIC.light.warn,
      warningColorHover: dark ? '#F0B45C' : '#A06A12',
      warningColorPressed: dark ? '#D79B3F' : '#8A5B10',
      successColor: SEMANTIC.light.ok,
      infoColor: SEMANTIC.light.info,

      // 桌面密度：比 Naive 默认再矮一点，鼠标点不费劲
      heightSmall: '28px',
      heightMedium: '34px',
      heightLarge: '38px'
    },
    Button: {
      textColorPrimary: dark ? a.onDark : '#FFFFFF',
      borderRadiusMedium: `${RADIUS.control}px`,
      fontWeight: '500'
    },
    Checkbox: {
      checkMarkColor: dark ? a.onDark : '#FFFFFF',
      borderRadius: `${RADIUS.chip}px`
    },
    Input: { borderRadius: `${RADIUS.control}px` },
    TreeSelect: { peers: { InternalSelection: { borderRadius: `${RADIUS.control}px` } } },
    Select: { peers: { InternalSelection: { borderRadius: `${RADIUS.control}px` } } },
    DatePicker: { peers: { Input: { borderRadius: `${RADIUS.control}px` } } },
    TimePicker: { peers: { Input: { borderRadius: `${RADIUS.control}px` } } },
    Dropdown: { borderRadius: `${RADIUS.row}px` },
    Popover: { borderRadius: `${RADIUS.row}px` },
    Tag: { borderRadius: `${RADIUS.pill}px` }
  }
}

/** 一次拿到两套东西 */
export function buildTheme(accent: AccentKey = 'teal', dark = false) {
  return {
    accent,
    dark,
    cssVars: cssVars(accent, dark),
    overrides: themeOverrides(accent, dark)
  }
}
