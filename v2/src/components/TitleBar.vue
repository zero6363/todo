<script setup lang="ts">
import { isTauri } from '@/api/tauri'
import { getCurrentWindow } from '@tauri-apps/api/window'

const win = isTauri ? getCurrentWindow() : null

function minimize() {
  win?.minimize()
}
function toggleMax() {
  win?.toggleMaximize()
}
function close() {
  win?.close()
}
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <svg class="mark" viewBox="0 0 16 16" aria-hidden="true">
        <rect x="1.5" y="1.5" width="13" height="13" rx="3.5" fill="none" stroke="currentColor" stroke-width="1.3" />
        <path d="M5 8.4l2 2 4-4.4" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>
      <span class="name">轻待办</span>
      <span class="ver">v2.3.2</span>
    </div>
    <div class="drag" data-tauri-drag-region />
    <div class="win-actions">
      <button class="wbtn" title="最小化" @click="minimize">
        <svg viewBox="0 0 12 12"><path d="M3 6h6" stroke="currentColor" stroke-width="1" /></svg>
      </button>
      <button class="wbtn" title="最大化" @click="toggleMax">
        <svg viewBox="0 0 12 12"><rect x="3.2" y="3.2" width="5.6" height="5.6" fill="none" stroke="currentColor" stroke-width="1" /></svg>
      </button>
      <button class="wbtn close" title="关闭" @click="close">
        <svg viewBox="0 0 12 12"><path d="M3.4 3.4l5.2 5.2M8.6 3.4L3.4 8.6" stroke="currentColor" stroke-width="1" /></svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  height: 38px;
  flex: 0 0 38px;
  display: flex;
  align-items: center;
  padding-left: 14px;
  user-select: none;
}
.brand {
  display: flex;
  align-items: center;
  gap: 7px;
  color: var(--ink-2);
}
.mark {
  width: 15px;
  height: 15px;
  color: var(--accent);
  opacity: 0.85;
}
.name {
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: 0.02em;
}
.ver {
  font-family: var(--font-num);
  font-size: 10px;
  color: var(--ink-3);
  border: 1px solid var(--border);
  border-radius: 999px;
  padding: 0 5px;
  line-height: 14px;
}
.drag {
  flex: 1;
  height: 100%;
}
.win-actions {
  display: flex;
  height: 100%;
}
.wbtn {
  width: 44px;
  height: 100%;
  border: 0;
  background: transparent;
  color: var(--ink-2);
  display: grid;
  place-items: center;
  cursor: default;
}
.wbtn svg {
  width: 12px;
  height: 12px;
}
.wbtn:hover {
  background: var(--hover);
}
.wbtn.close:hover {
  background: var(--down);
  color: #fff;
}
</style>
