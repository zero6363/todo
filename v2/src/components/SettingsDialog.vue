<script setup lang="ts">
import { ref, watch } from 'vue'
import { NInputNumber, NSelect, NSwitch, NTimePicker } from 'naive-ui'
import AppDialog from '@/components/AppDialog.vue'
import { api } from '@/api'
import { saveSettings, state } from '@/stores/app'
import { ACCENTS, type AccentKey } from '@/theme/theme'
import type { BackupInfo } from '@/api/types'

const props = defineProps<{ show: boolean }>()
const emit = defineEmits<{ (e: 'update:show', v: boolean): void }>()

const defaultRemind = ref(15)
const nagOn = ref(true)
const nagEvery = ref(30)
const defaultClock = ref('14:00')
const morningClock = ref('08:00')
const snooze = ref<Array<number | null>>([10, 30, 60])
const accent = ref<AccentKey>('teal')
const initialAccent = ref<AccentKey>('teal')
const startView = ref<'all' | 'today'>('all')
const committed = ref(false)
const saving = ref(false)
const autostart = ref(false)
const autostartError = ref('')
const saveError = ref('')
const backupMsg = ref('')
const backingUp = ref(false)
const backups = ref<BackupInfo[]>([])
const dataBusy = ref(false)
const copied = ref(false)

watch(
  () => props.show,
  async (v) => {
    if (!v) return
    defaultRemind.value = state.settings.defaultRemind
    nagOn.value = state.settings.nagOn
    nagEvery.value = state.settings.nagEvery
    defaultClock.value = state.settings.defaultClock
    morningClock.value = state.settings.morningClock || '08:00'
    accent.value = (state.settings.accent as AccentKey) || 'teal'
    initialAccent.value = accent.value
    startView.value = state.settings.startView === 'today' ? 'today' : 'all'
    committed.value = false
    autostartError.value = ''
    saveError.value = ''
    backupMsg.value = ''
    const base = [...state.settings.snoozeSet]
    snooze.value = [base[0] ?? 10, base[1] ?? 30, base[2] ?? 60]
    try {
      autostart.value = await api.getAutostart()
    } catch (e) {
      autostart.value = false
      autostartError.value = `读取开机自启状态失败：${String(e)}`
    }
    try {
      backups.value = await api.listBackups()
    } catch {
      backups.value = []
    }
  }
)

const remindOptions = [
  { label: '不提醒', value: -1 },
  { label: '准点', value: 0 },
  { label: '提前 5 分钟', value: 5 },
  { label: '提前 15 分钟', value: 15 },
  { label: '提前 30 分钟', value: 30 },
  { label: '提前 1 小时', value: 60 },
  { label: '提前 1 天', value: 1440 }
]

const nagOptions = [
  { label: '每 10 分钟', value: 10 },
  { label: '每 15 分钟', value: 15 },
  { label: '每 30 分钟', value: 30 },
  { label: '每 1 小时', value: 60 }
]

const startOptions = [
  { label: '全部', value: 'all' },
  { label: '今天', value: 'today' }
]

/** 点一下即时生效，取消时回滚 */
function applyAccent(k: AccentKey) {
  accent.value = k
  state.settings.accent = k
}

function close(v: boolean) {
  if (!v) {
    if (!committed.value) state.settings.accent = initialAccent.value
    committed.value = false
  }
  emit('update:show', v)
}

async function openDataDir() {
  backupMsg.value = ''
  try {
    await api.openDataDir()
  } catch (e) {
    backupMsg.value = `打开数据目录失败：${String(e)}`
  }
}

async function backupDatabase() {
  backingUp.value = true
  backupMsg.value = ''
  try {
    const path = await api.backupDatabase()
    backupMsg.value = `已备份到 ${path}`
    backups.value = await api.listBackups()
  } catch (e) {
    backupMsg.value = `备份失败：${String(e)}`
  } finally {
    backingUp.value = false
  }
}

async function copyPath() {
  try {
    await navigator.clipboard.writeText(state.dbPath)
    copied.value = true
    window.setTimeout(() => (copied.value = false), 1500)
  } catch {
    backupMsg.value = '复制失败，请手动选中路径复制'
  }
}

async function restoreLatest() {
  const latest = backups.value[0]
  if (!latest) {
    backupMsg.value = '还没有可恢复的备份，先点一次「备份数据库」'
    return
  }
  if (!window.confirm(`恢复 ${latest.name}？当前数据会先留一份，然后应用会重启。`)) return
  dataBusy.value = true
  backupMsg.value = ''
  try {
    await api.restoreBackup(latest.path)
  } catch (e) {
    backupMsg.value = `恢复失败：${String(e)}`
    dataBusy.value = false
  }
}

async function exportDatabase() {
  dataBusy.value = true
  backupMsg.value = ''
  try {
    const path = await api.exportDatabase()
    backupMsg.value = `已导出到 ${path}`
  } catch (e) {
    backupMsg.value = `导出失败：${String(e)}`
  } finally {
    dataBusy.value = false
  }
}

async function save() {
  saving.value = true
  autostartError.value = ''
  saveError.value = ''
  try {
    const values = snooze.value
      .map((v, i) => (v && v > 0 ? Math.round(v) : [10, 30, 60][i]))
      .filter((v, i, a) => a.indexOf(v) === i)
      .sort((a, b) => a - b)
    while (values.length < 3) values.push([10, 30, 60][values.length])
    // 先写设置：即使开机自启写注册表失败，其它设置也已经保存。
    await saveSettings({
      ...state.settings,
      defaultRemind: defaultRemind.value,
      nagOn: nagOn.value,
      nagEvery: nagEvery.value,
      defaultClock: defaultClock.value,
      morningClock: morningClock.value,
      accent: accent.value,
      startView: startView.value,
      snoozeSet: values.slice(0, 3)
    })
    committed.value = true
    try {
      // 注册表失败只回滚这一项，不再把整页设置一起卡住
      await api.setAutostart(autostart.value)
    } catch (e) {
      autostartError.value = `设置已保存，但开机自启没生效：${String(e)}`
      return
    }
    emit('update:show', false)
  } catch (e) {
    saveError.value = `保存失败：${String(e)}`
  } finally {
    saving.value = false
  }
}
</script>

<template>
  <AppDialog
    :show="show"
    title="设置"
    eyebrow="偏好"
    width="600px"
    @update:show="close"
  >
    <div class="sect">
      <div class="sect-h">外观</div>
      <div class="line">
        <span class="lab">主题色</span>
        <div class="ctl swatches">
          <button
            v-for="(p, k) in ACCENTS"
            :key="k"
            class="sw"
            :class="{ on: accent === k }"
            :title="`换成${p.name}`"
            @click="applyAccent(k as AccentKey)"
          >
            <span class="sw-dot" :style="{ background: p.dot ?? p.light }" />
            <span class="sw-name">{{ p.name }}</span>
          </button>
        </div>
      </div>
      <p class="tip">浅色唯一版，只换强调色；中性色和语义色不动。</p>
    </div>

    <div class="sect">
      <div class="sect-h">新任务默认</div>
      <div class="line">
        <span class="lab">提前多久提醒</span>
        <NSelect v-model:value="defaultRemind" :options="remindOptions" size="small" class="ctl" />
      </div>
      <div class="line">
        <span class="lab">不写时间时按几点算</span>
        <NTimePicker :formatted-value="defaultClock as any" format="HH:mm" value-format="HH:mm" size="small" placeholder="选择时间" class="ctl" @update:formatted-value="(v: any) => (defaultClock = v ?? '14:00')" />
      </div>
      <div class="line">
        <span class="lab">「明天早上」按几点</span>
        <NTimePicker :formatted-value="morningClock as any" format="HH:mm" value-format="HH:mm" size="small" placeholder="选择时间" class="ctl" @update:formatted-value="(v: any) => (morningClock = v ?? '08:00')" />
      </div>
      <p class="tip">不写时间的任务排到这个钟点；今天这个点已经过了就顺延到明天。</p>
    </div>

    <div class="sect">
      <div class="sect-h">到点没做完</div>
      <div class="line">
        <span class="lab">过期后反复提醒</span>
        <div class="ctl right">
          <NSwitch v-model:value="nagOn" size="small" />
          <NSelect v-model:value="nagEvery" :options="nagOptions" size="small" :disabled="!nagOn" class="nag" />
        </div>
      </div>
      <p class="tip">开着的话，提醒卡片被忽略后会按间隔再响，直到完成或改期。</p>
    </div>

    <div class="sect">
      <div class="sect-h">「稍后」档位</div>
      <div class="line">
        <span class="lab">三个常用档（分钟）</span>
        <div class="ctl right">
          <NInputNumber v-for="(_, i) in snooze" :key="i" v-model:value="snooze[i]" :min="1" :max="10080" size="small" class="sn" />
        </div>
      </div>
      <p class="tip">提醒卡片上按这三档排「稍后」，另外还带「明天早上」和「几天几小时几分」自定义；都只推提醒时间，不动任务本身的时间。</p>
    </div>

    <div class="sect">
      <div class="sect-h">启动</div>
      <div class="line">
        <span class="lab">启动时先看</span>
        <NSelect v-model:value="startView" :options="startOptions" size="small" class="ctl" />
      </div>
      <p class="tip">选“今天”更聚焦当天；选“全部”能先看到所有没完成的任务。</p>
      <div class="line">
        <span class="lab">开机自动启动</span>
        <div class="ctl right">
          <NSwitch v-model:value="autostart" size="small" />
        </div>
      </div>
      <p class="tip">登录 Windows 后自动启动，启动后收进托盘；提醒仍会照常弹出。</p>
      <p v-if="autostartError" class="err">{{ autostartError }}</p>
    </div>

    <div class="sect">
      <div class="sect-h">数据</div>
      <div class="line">
        <span class="lab">数据库</span>
        <span class="path" :title="state.dbPath">{{ state.dbPath || '—' }}</span>
        <button class="btn mini" :disabled="!state.dbPath" @click="copyPath">
          {{ copied ? '已复制' : '复制' }}
        </button>
      </div>
      <div class="line">
        <span class="lab"></span>
        <div class="ctl data-actions">
          <button class="btn ghost" @click="openDataDir">打开数据目录</button>
          <button class="btn ghost" :disabled="backingUp || dataBusy" @click="backupDatabase">
            {{ backingUp ? '备份中…' : '立即备份' }}
          </button>
        </div>
      </div>
      <div class="line">
        <span class="lab"></span>
        <div class="ctl data-actions">
          <button class="btn ghost" :disabled="dataBusy || !backups.length" @click="restoreLatest">
            恢复最近备份
          </button>
          <button class="btn ghost" :disabled="dataBusy" @click="exportDatabase">导出 JSON</button>
          <span class="backup-count">{{ backups.length }} 份备份</span>
        </div>
      </div>
      <p v-if="backupMsg" class="tip backup-msg">{{ backupMsg }}</p>
      <p class="tip">
        启动时每天自动留一份备份，保留最近 7 份；恢复前会把当前库另存一份。手动备份和恢复都在数据库旁的 backups 文件夹里。
      </p>
    </div>

    <p v-if="saveError" class="err save-err">{{ saveError }}</p>

    <template #footer>
      <button class="btn ghost" @click="close(false)">取消</button>
      <button class="btn primary" :disabled="saving" @click="save">{{ saving ? '保存中…' : '保存' }}</button>
    </template>
  </AppDialog>
</template>

<style scoped>
.sect {
  padding: 3px 0 11px;
  border-bottom: 1px solid var(--hair);
  margin-bottom: 9px;
}
.sect:first-child {
  padding-top: 0;
}
.sect:last-child {
  border-bottom: 0;
  margin-bottom: 0;
}
.sect-h {
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
  margin-bottom: 8px;
}
.line {
  display: flex;
  align-items: center;
  gap: 12px;
  min-height: 32px;
  margin-bottom: 4px;
}
.lab {
  font-size: 12.5px;
  color: var(--ink-2);
  width: 150px;
  flex: 0 0 150px;
}
.ctl {
  flex: 1;
}
.ctl.right {
  display: flex;
  align-items: center;
  gap: 10px;
  justify-content: flex-end;
}
.nag {
  width: 128px;
}
.sn {
  width: 92px;
}
.tip {
  margin: 4px 0 0;
  font-size: 11.5px;
  color: var(--ink-3);
  line-height: 1.5;
  padding-left: 162px;
}
.err {
  margin: 4px 0 0;
  font-size: 11.5px;
  color: var(--down);
  line-height: 1.5;
  padding-left: 162px;
}
.save-err {
  padding-left: 0;
}
.path {
  flex: 1;
  min-width: 0;
  font-family: var(--font-num);
  font-size: 11px;
  color: var(--ink-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.data-actions {
  display: flex;
  align-items: center;
  gap: 8px;
  justify-content: flex-start;
}
.backup-count {
  font-size: 10.5px;
  color: var(--ink-3);
}
.backup-msg {
  color: var(--ink-2);
  white-space: normal;
  overflow-wrap: anywhere;
  word-break: normal;
}
.swatches {
  display: flex;
  gap: 8px;
}
.sw {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 30px;
  padding: 0 12px 0 10px;
  border: 1px solid var(--hair-2);
  border-radius: 999px;
  background: transparent;
  color: var(--ink-2);
  font-size: 12.5px;
  cursor: default;
}
.sw:hover {
  background: var(--hover);
}
.sw.on {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--ink-1);
}
.sw-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.28), 0 0 0 1px rgba(0, 0, 0, 0.08);
}
.sw-name {
  letter-spacing: 0.02em;
}
.btn {
  height: 30px;
  padding: 0 14px;
  border: 1px solid transparent;
  border-radius: var(--r-control);
  font-size: 12.5px;
  cursor: default;
}
.btn.ghost {
  border-color: var(--border);
  background: transparent;
  color: var(--ink-1);
}
.btn.ghost:hover {
  background: var(--hover);
}
.btn.mini {
  height: 24px;
  padding: 0 8px;
  border-color: var(--hair-2);
  background: transparent;
  color: var(--ink-3);
  font-size: 11px;
}
.btn.mini:hover {
  border-color: var(--accent);
  color: var(--accent);
}
.btn.primary {
  background: var(--accent);
  color: var(--accent-ink);
  font-weight: 500;
}
.btn.primary:hover {
  background: var(--accent-hover);
}
.btn.primary:disabled {
  opacity: 0.6;
}
.btn:disabled {
  cursor: default;
  opacity: 0.6;
}
</style>
