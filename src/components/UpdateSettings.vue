<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { invokeCommand, isTauriRuntime } from '../data/tauri'

const props = defineProps<{ beforeInstall: () => Promise<void> }>()
const proxyMode = defineModel<'auto' | 'manual'>('proxyMode', { required: true })
const proxyUrl = defineModel<string>('proxyUrl', { required: true })
const activeProxy = computed(() => proxyMode.value === 'manual' ? proxyUrl.value.trim() : null)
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
watch([proxyMode, proxyUrl], () => {
  info.value = null
  message.value = ''
  error.value = ''
  progress.value = null
})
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
  if (activeProxy.value === '') {
    error.value = '请填写手动代理地址，或选择自动模式。'
    return
  }
  if (!isTauriRuntime()) {
    message.value = '请在桌面版中检查更新。'
    return
  }
  busy.value = 'checking'
  message.value = '正在检查更新…'
  try {
    const result = await invokeCommand<UpdateInfo>('check_update', { proxyUrl: activeProxy.value })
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
    await invokeCommand('apply_update', { expectedVersion: info.value.latestVersion, onProgress, proxyUrl: activeProxy.value })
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
      <label class="update-proxy-label" for="update-proxy-mode">更新代理</label>
      <select id="update-proxy-mode" v-model="proxyMode" class="update-proxy-input" :disabled="!!busy" aria-describedby="update-proxy-help">
        <option value="auto">自动（跟随系统代理）</option>
        <option value="manual">手动配置</option>
      </select>
      <p v-if="proxyMode === 'auto'" id="update-proxy-help" class="update-proxy-help">自动使用系统代理，无需填写地址；系统未配置代理时直接连接。请在本机代理软件中开启“系统代理”。仅浏览器扩展或 PAC 代理请改用手动配置。</p>
      <template v-else>
        <label class="update-proxy-label" for="update-proxy">代理地址</label>
        <input id="update-proxy" v-model="proxyUrl" class="update-proxy-input" type="text" :disabled="!!busy" placeholder="http://127.0.0.1:7890" aria-describedby="update-proxy-help" autocomplete="off" spellcheck="false" />
        <p id="update-proxy-help" class="update-proxy-help">支持 HTTP、HTTPS、SOCKS5、SOCKS5H，例如 socks5h://127.0.0.1:1080。端口以代理软件为准，不含账号、密码或路径。</p>
      </template>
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
