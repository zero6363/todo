<script setup lang="ts">
import { computed, ref } from 'vue'
import { counts, selectFirstVisible, state, type Filter } from '@/stores/app'
import type { TaskList } from '@/api/types'
import ListEditorDialog from './ListEditorDialog.vue'

defineEmits<{ (e: 'settings'): void; (e: 'help'): void }>()

const f = computed(() => state.filter)
const editorOpen = ref(false)
const editingList = ref<TaskList | null>(null)

function pick(kind: Filter['kind'], listId?: number) {
  state.filter = { kind, listId }
  selectFirstVisible()
}

function isOn(kind: Filter['kind'], listId?: number) {
  return f.value.kind === kind && (kind !== 'list' || f.value.listId === listId)
}

function listCount(l: TaskList) {
  return counts.value.byList[l.id] ?? 0
}

function openCreate() {
  editingList.value = null
  editorOpen.value = true
}

function openEdit(l: TaskList) {
  editingList.value = l
  editorOpen.value = true
}

function onSaved(id: number) {
  state.filter = { kind: 'list', listId: id }
  selectFirstVisible()
}
</script>

<template>
  <aside class="rail">
    <div class="scroll">
      <div class="sect">
        <button class="nav" :class="{ on: isOn('today') }" title="今天 + 未排时间" @click="pick('today')">
          <svg class="ico" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="3.1" fill="none" stroke="currentColor" stroke-width="1.2" />
            <path d="M8 1.4v1.4M8 13.2v1.4M1.4 8h1.4M13.2 8h1.4M3.3 3.3l1 1M11.7 11.7l1 1M12.7 3.3l-1 1M4.3 11.7l-1 1" stroke="currentColor" stroke-width="1.05" stroke-linecap="round" />
          </svg>
          <span class="label">今天</span>
          <span class="n num">{{ counts.today }}</span>
        </button>
        <button class="nav" :class="{ on: isOn('all') }" @click="pick('all')">
          <svg class="ico" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M8 1.8l5.4 3.1L8 8 2.6 4.9 8 1.8z" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linejoin="round" />
            <path d="M2.6 8L8 11.1 13.4 8M2.6 11.1L8 14.2l5.4-3.1" fill="none" stroke="currentColor" stroke-width="1.15" stroke-linejoin="round" />
          </svg>
          <span class="label">全部</span>
          <span class="n num">{{ counts.all }}</span>
        </button>
        <button class="nav" :class="{ on: isOn('done') }" @click="pick('done')">
          <svg class="ico" viewBox="0 0 16 16" aria-hidden="true">
            <circle cx="8" cy="8" r="6.1" fill="none" stroke="currentColor" stroke-width="1.2" />
            <path d="M5.2 8.2l2 2 3.6-4" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <span class="label">已完成</span>
          <span class="n num">{{ counts.done }}</span>
        </button>
      </div>

      <div class="sect">
        <div class="sect-h">
          <span>清单</span>
          <button class="add-list" title="新建清单" @click="openCreate">
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <path d="M6 2.2v7.6M2.2 6h7.6" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" />
            </svg>
          </button>
        </div>
        <div v-for="l in state.lists" :key="l.id" class="list-row">
          <button
            class="nav"
            :class="{ on: isOn('list', l.id) }"
            :title="`${l.name} · 未完成 ${listCount(l)} · 已完成 ${counts.doneByList[l.id] ?? 0}`"
            @click="pick('list', l.id)"
          >
            <span class="dot" :style="{ background: l.color }" />
            <span class="label" :title="l.name">{{ l.name }}</span>
            <span class="n num">{{ listCount(l) }}</span>
          </button>
          <button class="more" title="重命名 / 改色 / 删除" @click.stop="openEdit(l)">
            <svg viewBox="0 0 12 12" aria-hidden="true">
              <circle cx="2.5" cy="6" r="0.9" fill="currentColor" />
              <circle cx="6" cy="6" r="0.9" fill="currentColor" />
              <circle cx="9.5" cy="6" r="0.9" fill="currentColor" />
            </svg>
          </button>
        </div>
      </div>

      <div class="foot">
        <button class="nav subtle" @click="$emit('settings')">
          <svg class="ico" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M2.5 4.5h11M2.5 8h11M2.5 11.5h11" fill="none" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" />
            <circle cx="5" cy="4.5" r="1.25" fill="var(--panel-2)" stroke="currentColor" stroke-width="1.05" />
            <circle cx="10.5" cy="8" r="1.25" fill="var(--panel-2)" stroke="currentColor" stroke-width="1.05" />
            <circle cx="7" cy="11.5" r="1.25" fill="var(--panel-2)" stroke="currentColor" stroke-width="1.05" />
          </svg>
          <span class="label">设置</span>
        </button>
        <button class="nav subtle" title="快捷键（?）" @click="$emit('help')">
          <span class="help-q">?</span>
          <span class="label">快捷键</span>
        </button>
      </div>
    </div>
    <ListEditorDialog
      v-model:show="editorOpen"
      :list="editingList"
      @saved="onSaved"
      @deleted="pick('all')"
    />
  </aside>
</template>

<style scoped>
.rail {
  width: 236px;
  flex: 0 0 236px;
  height: 100%;
  max-height: 100%;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-height: 0;
  padding: 2px 0 0;
}
.scroll {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: 0 2px;
  display: flex;
  flex-direction: column;
}
.sect {
  margin-bottom: 18px;
}
.sect-h {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 10.5px;
  letter-spacing: 0.14em;
  color: var(--ink-3);
  padding: 0 6px 6px 10px;
}
.add-list {
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
}
.add-list:hover {
  background: var(--hover);
  color: var(--accent);
}
.add-list svg {
  width: 11px;
  height: 11px;
}
.list-row {
  position: relative;
}
.list-row .nav {
  padding-right: 30px;
}
.more {
  position: absolute;
  right: 5px;
  top: 50%;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--ink-3);
  display: grid;
  place-items: center;
  cursor: default;
  opacity: 0;
  transform: translateY(-50%);
}
.list-row:hover .more,
.more:focus-visible {
  opacity: 1;
}
.more:hover {
  background: var(--hover);
  color: var(--ink-1);
}
.more svg {
  width: 11px;
  height: 11px;
}
.nav {
  width: 100%;
  height: 34px;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 0 10px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--ink-2);
  font-size: 13px;
  cursor: default;
  text-align: left;
}
.nav:hover {
  background: var(--hover);
}
.nav.on {
  background: var(--bg);
  color: var(--ink-1);
  box-shadow: 0 1px 2px rgba(15, 35, 34, 0.06);
}
.ico {
  width: 15px;
  height: 15px;
  flex: 0 0 15px;
  color: var(--ink-3);
}
.nav.on .ico {
  color: var(--ink-2);
}
.label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.help-q {
  width: 15px;
  height: 15px;
  flex: 0 0 15px;
  display: grid;
  place-items: center;
  border: 1px solid var(--hair-2);
  border-radius: 50%;
  color: var(--ink-3);
  font-size: 10px;
  line-height: 1;
}
.n {
  font-size: 11.5px;
  color: var(--ink-3);
  min-width: 16px;
  text-align: right;
}
.nav.on .n {
  color: var(--ink-2);
}
.dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  margin: 0 4px;
  flex: 0 0 7px;
  opacity: 0.75;
}
.foot {
  margin-top: auto;
  padding: 8px 0 2px;
  border-top: 1px solid var(--hair);
}
.nav.subtle {
  color: var(--ink-3);
  font-size: 12.5px;
}
</style>
