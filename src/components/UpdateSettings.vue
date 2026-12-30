<script setup lang="ts">
import { computed, shallowRef } from 'vue'
import { invokeCommand, isTauriRuntime } from '../data/tauri'

const props = defineProps<{ beforeInstall: () => Promise<void> }>()
type UpdateInfo = { currentVersion: string; latestVersion: string; available: boolean; canInstall: boolean }
type UpdateProgress = {
  phase: 'connecting' | 'downloading' | 'retrying' | 'verifying' | 'restarting'
  downloadedBytes: number
  totalBytes: number | null
  attempt: number
}
const info = shallowRef<UpdateInfo | null>(null)
const busy = shallowRef<'checking' | 'installing' | null>(null)
const message = shallowRef('')
const error = shallowRef('')
const progress = shallowRef<UpdateProgress | null>(null)
const phaseLabels = {
  connecting: '正在连接更新服务…',
  downloading: '正在下载更新…',
  verifying: '下载完成，正在校验文件…',
  restarting: '校验通过，正在重启更新…',
}
const statusText = computed(() => {
  if (error.value) return ''
  const current = progress.value
  if (!current) return message.value
  if (current.phase === 'retrying') return `下载未完成，准备第 ${current.attempt} 次下载（将从头下载）…`
  if (current.phase === 'downloading' && current.attempt > 1) return `正在重新下载更新（第 ${current.attempt} 次）…`
  return phaseLabels[current.phase]
})
const downloadPercent = computed(() => {
  const current = progress.value
  if (!current?.totalBytes) return undefined
  return Math.min(100, Math.floor(current.downloadedBytes / current.totalBytes * 100))
})
const downloadSize = computed(() => {
  const current = progress.value
  if (!current) return ''
  const downloaded = formatBytes(current.downloadedBytes)
  return current.totalBytes
    ? `${downloaded} / ${formatBytes(current.totalBytes)}`
    : `已下载 ${downloaded} · 总大小未知`
})

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
}

async function checkForUpdates() {
  if (busy.value) return
  error.value = ''
  progress.value = null
  info.value = null
  if (!isTauriRuntime()) {
    message.value = '请在桌面版中检查更新。'
    return
  }
  busy.value = 'checking'
  message.value = '正在检查更新…'
  try {
    const result = await invokeCommand<UpdateInfo>('check_update')
    if (!result) throw new Error('未收到更新服务响应，请重试。')
    info.value = result
    message.value = result.available ? '发现新版本 v' + result.latestVersion : '当前已是最新版本。'
  } catch (reason) {
    error.value = reason instanceof Error ? reason.message : String(reason)
    message.value = ''
  } finally {
    busy.value = null
  }
}

async function installUpdate() {
  if (busy.value || !info.value?.available || !info.value.canInstall) return
  if (!window.confirm('下载完成后将关闭并重新打开 Office Reader。现在更新吗？')) return
  busy.value = 'installing'
  error.value = ''
  progress.value = null
  message.value = '正在保存阅读进度…'
  try {
    try {
      await props.beforeInstall()
    } catch {
      // Progress persistence must not prevent a user-requested update.
      message.value = '阅读进度保存失败，仍将继续更新…'
    }
    const { Channel } = await import('@tauri-apps/api/core')
    const onProgress = new Channel<UpdateProgress>()
    onProgress.onmessage = (next) => { progress.value = next }
    message.value = '正在连接更新服务…'
    await invokeCommand('apply_update', { expectedVersion: info.value.latestVersion, onProgress })
  } catch (reason) {
    error.value = reason instanceof Error ? reason.message : String(reason)
    message.value = ''
  } finally {
    busy.value = null
  }
}
</script>

<template>
  <section class="settings-card update-settings-card" :aria-busy="busy !== null">
    <div class="settings-card-heading"><h2>更新检查</h2></div>
    <div class="update-settings-body">
      <p v-if="statusText" class="update-status" role="status" aria-live="polite"><span v-if="busy" class="action-loading-spinner" aria-hidden="true"></span>{{ statusText }}</p>
      <div v-if="progress" class="update-download-progress" :class="{ 'update-download-failed': error }">
        <div class="update-download-meta"><span>下载进度</span><strong>{{ downloadPercent === undefined ? '总大小未知' : downloadPercent + '%' }}</strong></div>
        <progress class="update-download-track" aria-label="更新下载进度" :value="downloadPercent" max="100"></progress>
        <p class="update-download-size">{{ downloadSize }}</p>
      </div>
      <p v-if="error" class="update-status update-error" role="alert">{{ error }}</p>
      <p v-if="info?.available && !info.canInstall" class="update-status">请使用 Windows 单文件便携版进行自动更新。</p>
      <div class="update-actions">
        <button class="secondary-button" type="button" :disabled="!!busy" @click="checkForUpdates">{{ busy === 'checking' ? '检查中…' : '检查更新' }}</button>
        <button v-if="info?.available && info.canInstall" class="primary-button" type="button" :disabled="!!busy" @click="installUpdate">{{ busy === 'installing' ? '正在更新…' : '下载并重启更新' }}</button>
      </div>
    </div>
  </section>
</template>
