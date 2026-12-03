/**
 * 轻待办 v2 · 主题 token（浅色唯一版）
 * 数值来自 docs/ui-style/theme.ts，那边是设计稿，这边是运行时。
 * 产品已明确不做深色模式，故删掉全部 dark 字段。
 */
import type { GlobalThemeOverrides } from 'naive-ui'

export const FONT_SANS =
  '"Segoe UI Variable Text","Segoe UI","Microsoft YaHei UI","Microsoft YaHei",system-ui,sans-serif'
export const FONT_NUM = 'Bahnschrift,"Segoe UI Variable Display","Segoe UI",sans-serif'

export const RADIUS = { row: 8, control: 6, panel: 12, chip: 4, pill: 999 } as const
export const SPACE = { xs: 4, sm: 8, md: 12, lg: 16, xl: 20, xxl: 24, gutter: 32 } as const
export const LAYOUT = {
  titleBar: 38,
  detailPanel: 364,
  rail: 236,
  rowHeight: 58,
  spineX: 76,
  titleX: 92
} as const

export const SEMANTIC = {
  down: '#C0453C',
  warn: '#B77A16',
  ok: '#2F7A55',
  info: '#2C7A8C'
} as const

export type AccentKey = 'teal' | 'indigo' | 'ink' | 'white'

export interface AccentPalette {
  name: string
  light: string
  hover: string
  pressed: string
  soft: string
  page: string
  bg: string
  panel2: string
  rgb: string
  /** 色块里的小圆点，默认用 light；白色的强调色是近黑，点上要显示成白底 */
  dot?: string
}

export const ACCENTS: Record<AccentKey, AccentPalette> = {
  teal: {
    name: '青',
    light: '#176C6B', hover: '#1C8382', pressed: '#125857', soft: 'rgba(23,108,107,.10)',
    page: '#EDF1F0', bg: '#FAFCFB', panel2: '#F2F6F5', rgb: '16,38,38'
  },
  indigo: {
    name: '靛',
    light: '#4A46C9', hover: '#5E5AD8', pressed: '#3B37A6', soft: 'rgba(74,70,201,.10)',
    page: '#EEEFF5', bg: '#FBFBFE', panel2: '#F2F2F9', rgb: '26,26,64'
  },
  ink: {
    name: '墨',
    light: '#2B3039', hover: '#3A414D', pressed: '#1F242B', soft: 'rgba(43,48,57,.09)',
    page: '#F1F2F1', bg: '#FCFCFB', panel2: '#F4F4F2', rgb: '32,34,38'
  },
  white: {
    name: '白',
    light: '#1E1F22', hover: '#34363A', pressed: '#101113', soft: 'rgba(30,31,34,.07)',
    page: '#F5F6F7', bg: '#FFFFFF', panel2: '#F2F3F5', rgb: '24,26,30',
    dot: '#FFFFFF'
  }
}

const INK = { 1: '#0F2322', 2: '#3A4B4A', 3: '#6B7D7C' } as const
/** 白主题的文字也去绿：纯中性灰阶 */
const INK_NEUTRAL = { 1: '#141518', 2: '#41444A', 3: '#7A7E86' } as const

function inkFor(accent: AccentKey) {
  return accent === 'white' ? INK_NEUTRAL : INK
}

export const SHADOW_FLOAT =
  '0 1px 2px rgba(15,35,34,.06), 0 10px 28px -8px rgba(15,35,34,.14), 0 32px 64px -32px rgba(15,35,34,.16)'

export function cssVars(accent: AccentKey = 'teal'): Record<`--${string}`, string> {
  const a = ACCENTS[accent]
  const ink = inkFor(accent)
  return {
    '--page': a.page,
    '--bg': a.bg,
    '--panel-2': a.panel2,
    '--hover': `rgba(${a.rgb},.045)`,
    '--border': `rgba(${a.rgb},.12)`,
    '--hair': `rgba(${a.rgb},.07)`,
    '--hair-2': `rgba(${a.rgb},.10)`,
    '--tick': `rgba(${a.rgb},.16)`,
    '--ink-1': ink[1],
    '--ink-2': ink[2],
    '--ink-3': ink[3],
    '--accent': a.light,
    '--accent-hover': a.hover,
    '--accent-pressed': a.pressed,
    '--accent-ink': '#FFFFFF',
    '--accent-soft': a.soft,
    '--down': SEMANTIC.down,
    '--warn': SEMANTIC.warn,
    '--ok': SEMANTIC.ok,
    '--info': SEMANTIC.info,
    '--shadow-float': SHADOW_FLOAT,
    '--font-sans': FONT_SANS,
    '--font-num': FONT_NUM,
    '--r-row': `${RADIUS.row}px`,
    '--r-control': `${RADIUS.control}px`,
    '--r-panel': `${RADIUS.panel}px`,
    '--r-chip': `${RADIUS.chip}px`
  }
}

export function themeOverrides(accent: AccentKey = 'teal'): GlobalThemeOverrides {
  const a = ACCENTS[accent]
  const ink = inkFor(accent)
  return {
    common: {
      fontFamily: FONT_SANS,
      fontFamilyMono: FONT_NUM,
      fontSize: '14px',
      fontSizeSmall: '12.5px',
      borderRadius: `${RADIUS.control}px`,
      borderRadiusSmall: `${RADIUS.chip}px`,
      primaryColor: a.light,
      primaryColorHover: a.hover,
      primaryColorPressed: a.pressed,
      primaryColorSuppl: a.light,
      textColorBase: ink[1],
      textColor1: ink[1],
      textColor2: ink[2],
      textColor3: ink[3],
      bodyColor: a.bg,
      cardColor: a.bg,
      modalColor: a.bg,
      popoverColor: a.bg,
      inputColor: a.bg,
      borderColor: `rgba(${a.rgb},.14)`,
      dividerColor: `rgba(${a.rgb},.08)`,
      hoverColor: `rgba(${a.rgb},.045)`,
      pressedColor: `rgba(${a.rgb},.07)`,
      errorColor: SEMANTIC.down,
      errorColorHover: '#A93A32',
      errorColorPressed: '#8F3029',
      warningColor: SEMANTIC.warn,
      warningColorHover: '#A06A12',
      warningColorPressed: '#8A5B10',
      successColor: SEMANTIC.ok,
      infoColor: SEMANTIC.info,
      heightSmall: '28px',
      heightMedium: '34px',
      heightLarge: '38px'
    },
    Button: {
      textColorPrimary: '#FFFFFF',
      borderRadiusMedium: `${RADIUS.control}px`,
      fontWeight: '500'
    },
    Input: { borderRadius: `${RADIUS.control}px` },
    Dropdown: { borderRadius: `${RADIUS.row}px` },
    Popover: { borderRadius: `${RADIUS.row}px` },
    Tag: { borderRadius: `${RADIUS.pill}px` },
    Dialog: { borderRadius: `${RADIUS.panel}px` },
    Card: { borderRadius: `${RADIUS.panel}px` }
  } as GlobalThemeOverrides
}

export function buildTheme(accent: AccentKey = 'teal') {
  return { accent, cssVars: cssVars(accent), overrides: themeOverrides(accent) }
}
