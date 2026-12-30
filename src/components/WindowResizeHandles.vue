<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import type { Window } from '@tauri-apps/api/window'
import { isTauriRuntime } from '../data/tauri'

type ResizeDirection = Parameters<Window['startResizeDragging']>[0]
const desktop = isTauriRuntime()
const canResize = ref(false)
const directions: ResizeDirection[] = ['North', 'NorthEast', 'East', 'SouthEast', 'South', 'SouthWest', 'West', 'NorthWest']
let appWindow: Window | undefined
let unlistenResize: (() => void) | undefined
let disposed = false

async function syncWindowState() {
  if (!appWindow) return
  const [maximized, fullscreen] = await Promise.all([appWindow.isMaximized(), appWindow.isFullscreen()])
  canResize.value = !maximized && !fullscreen
}

async function startResize(direction: ResizeDirection) {
  if (canResize.value) await appWindow?.startResizeDragging(direction)
}

onMounted(async () => {
  if (!desktop) return
  const { getCurrentWindow } = await import('@tauri-apps/api/window')
  if (disposed) return
  appWindow = getCurrentWindow()
  const unlisten = await appWindow.onResized(syncWindowState)
  if (disposed) { unlisten(); return }
  unlistenResize = unlisten
  await syncWindowState()
})

onBeforeUnmount(() => {
  disposed = true
  unlistenResize?.()
})
</script>

<template>
  <template v-if="desktop && canResize">
    <div v-for="direction in directions" :key="direction" class="window-resize-handle" :class="`resize-${direction}`" :data-resize-direction="direction" aria-hidden="true" @mousedown.left.stop.prevent="startResize(direction)"></div>
  </template>
</template>

<style scoped>
.window-resize-handle { position: fixed; z-index: 1000; touch-action: none; user-select: none; }
.resize-North, .resize-South { right: 10px; left: 10px; height: 6px; cursor: ns-resize; }
.resize-East, .resize-West { top: 10px; bottom: 10px; width: 6px; cursor: ew-resize; }
.resize-North { top: 0; }
.resize-South { bottom: 0; }
.resize-East { right: 0; }
.resize-West { left: 0; }
.resize-NorthEast, .resize-NorthWest, .resize-SouthEast, .resize-SouthWest { width: 10px; height: 10px; }
.resize-NorthEast { top: 0; right: 0; cursor: nesw-resize; }
.resize-NorthWest { top: 0; left: 0; cursor: nwse-resize; }
.resize-SouthEast { right: 0; bottom: 0; cursor: nwse-resize; }
.resize-SouthWest { bottom: 0; left: 0; cursor: nesw-resize; }
</style>
