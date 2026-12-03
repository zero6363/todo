<script setup lang="ts">
import { ref, watch } from 'vue'
import { NInputNumber, NSelect, NSwitch, NTimePicker } from 'naive-ui'
import AppDialog from '@/components/AppDialog.vue'
import { saveSettings, state } from '@/stores/app'
import { ACCENTS, type AccentKey } from '@/theme/theme'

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
const committed = ref(false)
const saving = ref(false)

watch(
  () => props.show,
  (v) => {
    if (!v) return
    defaultRemind.value = state.settings.defaultRemind
    nagOn.value = state.settings.nagOn
    nagEvery.value = state.settings.nagEvery
    defaultClock.value = state.settings.defaultClock
    morningClock.value = state.settings.morningClock || '08:00'
    accent.value = (state.settings.accent as AccentKey) || 'teal'
    initialAccent.value = accent.value
    committed.value = false
    const base = [...state.settings.snoozeSet]
    snooze.value = [base[0] ?? 10, base[1] ?? 30, base[2] ?? 60]
  }
)

const remindOptions = [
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

async function save() {
  saving.value = true
  try {
    await saveSettings({
      ...state.settings,
      defaultRemind: defaultRemind.value,
      nagOn: nagOn.value,
      nagEvery: nagEvery.value,
      defaultClock: defaultClock.value,
      morningClock: morningClock.value,
      accent: accent.value,
      snoozeSet: snooze.value.map((v, i) => (v && v > 0 ? Math.round(v) : [10, 30, 60][i]))
    })
    committed.value = true
    emit('update:show', false)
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
      <div class="sect-h">数据</div>
      <div class="line">
        <span class="lab">数据库</span>
        <span class="path">{{ state.dbPath || '—' }}</span>
      </div>
    </div>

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
.path {
  font-family: var(--font-num);
  font-size: 11px;
  color: var(--ink-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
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
</style>
