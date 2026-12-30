<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { isTauriRuntime } from '../data/tauri'

type AppWindow = {
  minimize: () => Promise<void>
  toggleMaximize: () => Promise<void>
  close: () => Promise<void>
  isMaximized: () => Promise<boolean>
  onResized: (handler: () => void) => Promise<() => void>
}

const maximized = ref(false)
let appWindow: AppWindow | undefined
let unlistenResize: (() => void) | undefined
let disposed = false

async function syncMaximized() {
  if (appWindow) maximized.value = await appWindow.isMaximized()
}

async function getAppWindow() {
  if (!isTauriRuntime()) return undefined
  if (!appWindow) {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    appWindow = getCurrentWindow()
  }
  return appWindow
}

async function minimize() {
  await (await getAppWindow())?.minimize()
}

async function toggleMaximize() {
  const window = await getAppWindow()
  if (!window) return
  await window.toggleMaximize()
  maximized.value = await window.isMaximized()
}

async function close() {
  await (await getAppWindow())?.close()
}

onMounted(async () => {
  const window = await getAppWindow()
  if (!window || disposed) return
  const unlisten = await window.onResized(syncMaximized)
  if (disposed) { unlisten(); return }
  unlistenResize = unlisten
  await syncMaximized()
})

onBeforeUnmount(() => {
  disposed = true
  unlistenResize?.()
})
</script>

<template>
  <div class="window-controls" role="group" aria-label="窗口控制" @mousedown.stop>
    <button type="button" class="window-control" title="最小化" aria-label="最小化" @click="minimize">—</button>
    <button type="button" class="window-control" :title="maximized ? '还原窗口' : '最大化'" :aria-label="maximized ? '还原窗口' : '最大化'" @click="toggleMaximize">{{ maximized ? '❐' : '□' }}</button>
    <button type="button" class="window-control window-control-close" title="关闭" aria-label="关闭" @click="close">×</button>
  </div>
</template>
