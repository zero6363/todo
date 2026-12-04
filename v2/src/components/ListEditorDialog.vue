<script setup lang="ts">
import { ref, watch } from 'vue'
import { NInput } from 'naive-ui'
import AppDialog from './AppDialog.vue'
import type { TaskList } from '@/api/types'
import { createList, deleteList, updateList } from '@/stores/app'

const props = defineProps<{ show: boolean; list: TaskList | null }>()
const emit = defineEmits<{
  (e: 'update:show', v: boolean): void
  (e: 'saved', id: number): void
  (e: 'deleted'): void
}>()

const COLORS = ['#6B7D7C', '#4A46C9', '#B7791F', '#C0453C', '#2F7D5B', '#7A5AA6', '#3B6FA0']

const name = ref('')
const color = ref(COLORS[0])
const busy = ref(false)
const error = ref('')
const confirming = ref(false)

watch(
  () => props.show,
  (v) => {
    if (!v) return
    name.value = props.list?.name ?? ''
    color.value = props.list?.color ?? COLORS[0]
    busy.value = false
    error.value = ''
    confirming.value = false
  },
  { immediate: true }
)

async function save() {
  const clean = name.value.trim()
  if (!clean || busy.value) return
  busy.value = true
  error.value = ''
  try {
    if (props.list) {
      await updateList(props.list.id, clean, color.value)
      emit('saved', props.list.id)
    } else {
      const id = await createList(clean, color.value)
      emit('saved', id)
    }
    emit('update:show', false)
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}

async function remove() {
  if (!props.list || busy.value) return
  busy.value = true
  error.value = ''
  try {
    await deleteList(props.list.id)
    emit('deleted')
    emit('update:show', false)
  } catch (e) {
    error.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <AppDialog
    :show="show"
    :title="list ? '编辑清单' : '新建清单'"
    eyebrow="LIST"
    width="420px"
    @update:show="emit('update:show', $event)"
  >
    <div class="field">
      <label class="lab">名称</label>
      <NInput
        v-model:value="name"
        placeholder="例如：工作、生活、读书"
        maxlength="24"
        show-count
        @keydown.enter="save"
      />
    </div>
    <div class="field">
      <label class="lab">颜色</label>
      <div class="colors">
        <button
          v-for="c in COLORS"
          :key="c"
          class="swatch"
          :class="{ on: color === c }"
          :style="{ background: c }"
          :title="c"
          @click="color = c"
        />
      </div>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
    <p v-if="confirming" class="confirm">
      删除「{{ list?.name }}」？里面的任务会移到其他清单，不会丢。
    </p>
    <template #footer>
      <button v-if="list && !confirming" class="btn danger" :disabled="busy" @click="confirming = true">
        删除清单
      </button>
      <template v-if="confirming">
        <button class="btn" @click="confirming = false">取消</button>
        <button class="btn danger solid" :disabled="busy" @click="remove">确认删除</button>
      </template>
      <template v-else>
        <button class="btn" @click="emit('update:show', false)">取消</button>
        <button class="btn primary" :disabled="!name.trim() || busy" @click="save">保存</button>
      </template>
    </template>
  </AppDialog>
</template>

<style scoped>
.field {
  margin-bottom: 18px;
}
.lab {
  display: block;
  margin-bottom: 7px;
  font-size: 11px;
  letter-spacing: 0.1em;
  color: var(--ink-3);
}
.colors {
  display: flex;
  gap: 10px;
}
.swatch {
  width: 24px;
  height: 24px;
  padding: 0;
  border: 2px solid transparent;
  border-radius: 50%;
  box-shadow: 0 0 0 1px var(--hair-2);
  cursor: default;
}
.swatch.on {
  border-color: var(--bg);
  box-shadow: 0 0 0 2px var(--accent);
}
.error {
  margin: 0 0 12px;
  font-size: 12px;
  color: var(--down);
}
.confirm {
  margin: 0;
  padding: 10px 12px;
  border-radius: 7px;
  background: rgba(192, 69, 60, 0.07);
  color: var(--ink-2);
  font-size: 12px;
  line-height: 1.5;
}
.btn {
  height: 30px;
  padding: 0 13px;
  border: 1px solid var(--hair-2);
  border-radius: 6px;
  background: var(--bg);
  color: var(--ink-2);
  font-size: 12.5px;
  cursor: default;
}
.btn:hover:not(:disabled) {
  border-color: var(--accent);
  color: var(--accent);
}
.btn.primary {
  border-color: transparent;
  background: var(--accent);
  color: var(--accent-ink);
}
.btn.primary:hover:not(:disabled) {
  background: var(--accent-hover);
  color: var(--accent-ink);
}
.btn.danger {
  margin-right: auto;
  border-color: transparent;
  background: transparent;
  color: var(--down);
}
.btn.danger:hover:not(:disabled) {
  background: rgba(192, 69, 60, 0.08);
  border-color: transparent;
  color: var(--down);
}
.btn.danger.solid {
  background: var(--down);
  color: #fff;
}
.btn:disabled {
  opacity: 0.45;
}
</style>
