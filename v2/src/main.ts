import { createApp } from 'vue'
import App from './App.vue'
import ReminderPanel from './components/ReminderPanel.vue'
import QuickAddPanel from './components/QuickAddPanel.vue'
import './theme/base.css'

// 同一个前端产物跑三种窗口：主窗、独立提醒窗、托盘快捷添加窗
const internals = (window as any).__TAURI_INTERNALS__
const label = internals?.metadata?.currentWindow?.label ?? ''
const isReminder = label === 'reminder' || location.hash.includes('panel=reminder')
const isQuick = label === 'quick' || location.hash.includes('panel=quick')

createApp(isReminder ? ReminderPanel : isQuick ? QuickAddPanel : App).mount('#app')
