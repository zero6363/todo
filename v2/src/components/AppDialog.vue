<script setup lang="ts">
/**
 * 全局统一的对话框外壳：遮罩、12px 圆角、标题区、可滚动内容、固定页脚。
 * 设置等弹窗都用它，避免 Naive UI 默认卡片和自绘小窗两套观感。
 */
import { nextTick, onBeforeUnmount, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    show: boolean
    title: string
    eyebrow?: string
    width?: string
  }>(),
  { eyebrow: '', width: '560px' }
)
const emit = defineEmits<{ (e: 'update:show', v: boolean): void }>()

const panel = ref<HTMLElement | null>(null)

function close() {
  emit('update:show', false)
}

function onKey(e: KeyboardEvent) {
  if (e.key !== 'Escape') return
  e.preventDefault()
  e.stopPropagation()
  close()
}

watch(
  () => props.show,
  (v) => {
    if (v) {
      window.addEventListener('keydown', onKey, true)
      void nextTick(() => panel.value?.focus())
    } else {
      window.removeEventListener('keydown', onKey, true)
    }
  },
  { immediate: true }
)

onBeforeUnmount(() => window.removeEventListener('keydown', onKey, true))
</script>

<template>
  <Teleport to="body">
    <Transition name="dlg">
      <div v-if="show" class="mask" @mousedown.self="close">
        <section
          ref="panel"
          class="sheet"
          :style="{ width }"
          role="dialog"
          aria-modal="true"
          tabindex="-1"
          :aria-label="title"
        >
          <header class="head">
            <div class="titles">
              <span v-if="eyebrow" class="eyebrow">{{ eyebrow }}</span>
              <h2 class="title">{{ title }}</h2>
            </div>
            <button class="x" title="关闭（Esc）" @click="close">
              <svg viewBox="0 0 14 14" aria-hidden="true">
                <path d="M4 4l6 6M10 4l-6 6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
              </svg>
            </button>
          </header>
          <div class="body">
            <slot />
          </div>
          <footer v-if="$slots.footer" class="foot">
            <slot name="footer" />
          </footer>
        </section>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.mask {
  position: fixed;
  inset: 0;
  z-index: 1000;
  display: grid;
  place-items: center;
  padding: 28px;
  background: rgba(16, 26, 32, 0.28);
  backdrop-filter: blur(2px);
}
.sheet {
  max-height: calc(100vh - 56px);
  display: flex;
  flex-direction: column;
  min-height: 0;
  background: var(--bg);
  border: 1px solid var(--border);
  border-radius: var(--r-panel);
  box-shadow: var(--shadow-float);
  outline: none;
  overflow: hidden;
}
.head {
  flex: 0 0 64px;
  height: 64px;
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 0 16px 0 22px;
  border-bottom: 1px solid var(--hair);
}
.titles {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.eyebrow {
  font-size: 10px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
}
.title {
  margin: 0;
  font-size: 18px;
  line-height: 1.2;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--ink-1);
}
.x {
  width: 28px;
  height: 28px;
  flex: 0 0 28px;
  padding: 0;
  border: 0;
  border-radius: var(--r-control);
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
}
.x:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.x svg {
  width: 13px;
  height: 13px;
}
.body {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 12px 22px 6px;
  overscroll-behavior: contain;
}
.foot {
  flex: 0 0 58px;
  height: 58px;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  padding: 0 20px;
  border-top: 1px solid var(--hair);
}
.dlg-enter-active,
.dlg-leave-active {
  transition: opacity 0.16s ease;
}
.dlg-enter-active .sheet,
.dlg-leave-active .sheet {
  transition: transform 0.16s ease, opacity 0.16s ease;
}
.dlg-enter-from,
.dlg-leave-to {
  opacity: 0;
}
.dlg-enter-from .sheet,
.dlg-leave-to .sheet {
  opacity: 0;
  transform: translateY(8px) scale(0.99);
}
</style>
