<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import { invokeCommand, isTauriRuntime } from '../data/tauri'
import { isSupported, mergeEntries, sourceKey, type CatalogEntry } from '../data/sourceLibrary'
import type { ReaderSettings } from '../data/reader'
import AppIcon from './AppIcon.vue'

const mode = defineModel<ReaderSettings['sourceMode']>('mode', { required: true })
const probing = shallowRef(false)
const latency = shallowRef<number>()
const probeError = shallowRef('')
watch(mode, () => { latency.value = undefined; probeError.value = '' })

async function probe() {
  probing.value = true
  latency.value = undefined
  probeError.value = ''
  try {
    latency.value = await invokeCommand<number>('source_probe', { mode: mode.value })
  } catch (error) {
    probeError.value = error instanceof Error ? error.message : String(error)
  } finally {
    probing.value = false
  }
}

const props = defineProps<{ sources: CatalogEntry[]; hasBooks: boolean; busy: boolean }>()
const emit = defineEmits<{ clear: [] }>()
const desktop = isTauriRuntime()
const builtin = { name: '七猫', group: '内置', url: 'https://api-bc.wtzw.com' }
const remote = shallowRef<CatalogEntry[]>([])
const loading = shallowRef(false)
const failed = shallowRef(false)
const filter = shallowRef('')
const limit = shallowRef(40)
const entries = computed(() => {
  const local = mergeEntries([builtin], props.sources, sourceKey)
  const localKeys = new Set(local.map(sourceKey))
  const online = remote.value.filter(source => source.url && !localKeys.has(sourceKey(source)))
  return mergeEntries(local, online, sourceKey)
})
const filtered = computed(() => {
  const needle = filter.value.trim().toLowerCase()
  return needle ? entries.value.filter(item => [item.name, item.group, item.url].join(' ').toLowerCase().includes(needle)) : entries.value
})
const visible = computed(() => filtered.value.slice(0, limit.value).map(source => ({ ...source, supported: isSupported(source) })))
watch(filter, () => { limit.value = 40 })
watch(() => props.sources, () => { filter.value = '' })

async function refresh() {
  loading.value = true
  failed.value = false
  try {
    remote.value = await invokeCommand<CatalogEntry[]>('source_catalog', { mode: mode.value }) ?? []
  } catch {
    failed.value = true
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <details class="source-catalog" :open="sources.length > 0">
    <summary class="source-catalog-head">
      <strong>书源状态</strong><span>{{ entries.length }} 条</span><AppIcon name="chevron" size="14" />
    </summary>
    <div v-if="desktop" class="source-network">
      <label>书源连接
        <select v-model="mode" :disabled="probing || loading">
          <option value="auto">自动选择</option><option value="direct">强制直连</option><option value="system">系统代理</option>
        </select>
      </label>
      <span role="status">{{ probing ? '正在验证搜索、目录和正文…' : probeError ? '检测失败' : latency != null ? '七猫可用 · ' + latency + ' ms' : mode === 'auto' ? '七猫直连，刷新列表跟随系统' : '七猫尚未检测' }}</span>
      <button type="button" class="text-button" :disabled="probing" @click="probe">{{ probing ? '检测中…' : '检测七猫' }}</button>
    </div>
    <p v-if="probeError" class="source-error" role="alert">{{ probeError }}</p>
    <div v-if="desktop || sources.length || hasBooks" class="source-catalog-actions">
      <input v-if="entries.length > 5" v-model="filter" type="search" placeholder="筛选书源名称、分组或网址" aria-label="筛选书源" />
      <button v-if="desktop" type="button" class="text-button" :disabled="loading" @click="refresh">{{ loading ? '正在刷新…' : failed ? '重试' : '联网刷新书源' }}</button>
      <button v-if="sources.length || hasBooks" type="button" class="text-button" :disabled="busy" @click="emit('clear')">清空导入</button>
    </div>
    <p v-if="failed" class="source-error" role="status">无法刷新在线列表，已保留当前书源。仍可搜索或导入 JSON。</p>
    <div class="source-catalog-list">
      <div v-for="source in visible" :key="source.url" class="source-catalog-row">
        <span class="source-status" :class="{ supported: source.supported, online: source.supported && latency != null, failed: source.supported && probeError }"></span>
        <strong :title="source.url">{{ source.name }}</strong><span>{{ source.group }}</span>
        <span>{{ source.supported ? '支持搜索、目录和正文' : '暂未适配' }}</span>
      </div>
      <span v-if="!filtered.length">没有匹配的书源</span>
      <button v-if="filtered.length > limit" class="text-button" type="button" @click="limit += 40">显示更多</button>
    </div>
  </details>
</template>
