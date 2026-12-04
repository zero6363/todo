<script setup lang="ts">
import { computed } from 'vue'
import type { FilterKind } from '@/stores/app'

const props = defineProps<{ kind: FilterKind; query?: string; doneCount?: number }>()
const emit = defineEmits<{ (e: 'add'): void }>()

const canAdd = computed(() => !props.query?.trim() && props.kind !== 'done')

const text = computed(() => {
  const q = props.query?.trim()
  if (q) return { t: '没有找到匹配的任务', d: `没有标题、备注或清单包含「${q}」` }
  if (props.kind === 'done') return { t: '还没有完成的任务', d: '完成任务后会归档到这里' }
  if (props.kind === 'today') return { t: '今天清空了', d: '在上面写一句就加一条，例如「明天下午三点 评审」' }
  if (props.kind === 'list') {
    if ((props.doneCount ?? 0) > 0) {
      return {
        t: '这个清单没有未完成任务',
        d: `这里还有 ${props.doneCount} 条已完成，去左侧「已完成」里回看`
      }
    }
    return { t: '这个清单是空的', d: '写一条，新任务会落到当前清单' }
  }
  return { t: '一条都没有', d: '写一句带上时间，回车就加上了' }
})
</script>

<template>
  <div class="empty">
    <svg class="art" viewBox="0 0 96 60" aria-hidden="true">
      <path d="M6 46h84" stroke="currentColor" stroke-width="1" opacity=".2" />
      <path d="M16 46V34M28 46V26M40 46V40M52 46V22M64 46V32M76 46V28" stroke="currentColor" stroke-width="1" opacity=".26" />
      <circle cx="52" cy="22" r="2" fill="currentColor" opacity=".5" />
      <path d="M52 22V10" stroke="currentColor" stroke-width="1" opacity=".3" stroke-dasharray="2 3" />
    </svg>
    <p class="t">{{ text.t }}</p>
    <p class="d">{{ text.d }}</p>
    <button v-if="canAdd" class="cta" @click="emit('add')">写第一条</button>
  </div>
</template>

<style scoped>
.empty {
  flex: 1;
  min-height: 280px;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  color: var(--ink-3);
  padding-bottom: 24px;
}
.art {
  width: 96px;
  height: 60px;
  color: var(--ink-2);
  opacity: 0.55;
  margin-bottom: 12px;
}
.t {
  margin: 0 0 3px;
  font-size: 13px;
  color: var(--ink-2);
}
.d {
  max-width: 300px;
  margin: 0;
  font-size: 11.5px;
  color: var(--ink-3);
  text-align: center;
  line-height: 1.55;
  overflow-wrap: anywhere;
}
.cta {
  margin-top: 14px;
  height: 28px;
  padding: 0 12px;
  border: 1px solid var(--accent);
  border-radius: 6px;
  background: transparent;
  color: var(--accent);
  font-size: 11.5px;
  cursor: default;
}
.cta:hover {
  background: var(--accent-soft, rgba(74, 70, 201, 0.08));
}
</style>
