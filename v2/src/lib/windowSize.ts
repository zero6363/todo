import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window'
import { isTauri } from '@/api'

const KEY = 'lighttodo.windowSize.v1'
const MIN_W = 1040
const MIN_H = 640
const MAX_W = 1800
const MAX_H = 1100

interface SavedSize {
  w: number
  h: number
}

function read(): SavedSize | null {
  try {
    const raw = localStorage.getItem(KEY)
    if (!raw) return null
    const parsed = JSON.parse(raw) as Partial<SavedSize>
    if (!parsed || !Number.isFinite(parsed.w) || !Number.isFinite(parsed.h)) return null
    return {
      w: Math.min(MAX_W, Math.max(MIN_W, Math.round(parsed.w!))),
      h: Math.min(MAX_H, Math.max(MIN_H, Math.round(parsed.h!)))
    }
  } catch {
    return null
  }
}

/** 记住主窗口尺寸；启动时恢复，用户拖动后防抖保存。 */
export async function installWindowSizeMemory(): Promise<() => void> {
  if (!isTauri) return () => {}

  let win: ReturnType<typeof getCurrentWindow>
  try {
    win = getCurrentWindow()
  } catch {
    return () => {}
  }

  const saved = read()
  if (saved) {
    try {
      await win.setSize(new LogicalSize(saved.w, saved.h))
    } catch {
      /* 权限或平台不支持时保持默认尺寸 */
    }
  }

  let timer: number | undefined
  const onResize = () => {
    const w = window.innerWidth
    const h = window.innerHeight
    if (w < MIN_W || h < MIN_H) return
    if (timer) window.clearTimeout(timer)
    timer = window.setTimeout(async () => {
      timer = undefined
      try {
        // 最大化时记录的是屏幕尺寸，下次恢复会变成异常大的普通窗口，直接跳过。
        if (await win.isMaximized()) return
        localStorage.setItem(
          KEY,
          JSON.stringify({
            w: Math.min(MAX_W, w),
            h: Math.min(MAX_H, h)
          })
        )
      } catch {
        /* localStorage 不可用时静默跳过 */
      }
    }, 320)
  }

  window.addEventListener('resize', onResize)
  return () => {
    window.removeEventListener('resize', onResize)
    if (timer) window.clearTimeout(timer)
  }
}
