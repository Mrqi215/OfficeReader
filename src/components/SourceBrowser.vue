<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import { useDialogFocus } from '../composables/useDialogFocus'
import { invokeCommand, isTauriRuntime, type SourceSearchBook } from '../data/tauri'

type SourceCatalogEntry = { name: string; url: string; supported: boolean; reason: string }
const emit = defineEmits<{ close: []; add: [book: SourceSearchBook] }>()
const panel = ref<HTMLElement | null>(null)
const query = shallowRef('')
const results = shallowRef<SourceSearchBook[]>([])
const catalog = shallowRef<SourceCatalogEntry[]>([])
const page = shallowRef(1)
const hasMore = shallowRef(false)
const loading = shallowRef(false)
const searched = shallowRef(false)
const error = shallowRef('')
let version = 0
let disposed = false
let submittedQuery = ''
useDialogFocus(panel, () => emit('close'))

watch(query, () => {
  version += 1
  results.value = []
  error.value = ''
  loading.value = false
  searched.value = false
  hasMore.value = false
  page.value = 1
})

async function search(nextPage = 1) {
  const needle = nextPage === 1 ? query.value.trim() : submittedQuery
  if (!needle || loading.value) return
  if (!isTauriRuntime()) {
    error.value = '请在桌面版中搜索在线书源。'
    return
  }
  const request = ++version
  loading.value = true
  error.value = ''
  try {
    const next = await invokeCommand<SourceSearchBook[]>('source_search', { query: needle, page: nextPage }) ?? []
    if (request !== version) return
    searched.value = true
    submittedQuery = needle
    if (!next.length && nextPage > 1) {
      hasMore.value = false
      error.value = '已经是最后一页'
      return
    }
    results.value = next
    page.value = nextPage
    hasMore.value = next.length >= 10
  } catch (reason) {
    if (request === version) error.value = reason instanceof Error ? reason.message : String(reason)
  } finally {
    if (request === version) loading.value = false
  }
}

onMounted(async () => {
  if (!isTauriRuntime()) return
  try {
    const entries = await invokeCommand<SourceCatalogEntry[]>('source_catalog') ?? []
    if (!disposed) catalog.value = entries
  } catch (reason) {
    if (!disposed) error.value = reason instanceof Error ? reason.message : '书源状态加载失败，请重新打开后重试'
  }
})
onBeforeUnmount(() => { disposed = true; version += 1 })
</script>

<template>
  <div class="source-overlay" role="presentation" @click.self="emit('close')">
    <section ref="panel" class="source-panel" role="dialog" aria-modal="true" aria-labelledby="source-title" :aria-busy="loading">
      <header class="source-panel-head">
        <div><h2 id="source-title">书源搜索</h2><p>按书名或作者搜索，加入书库后按需读取章节。</p></div>
        <button class="source-close" type="button" aria-label="关闭书源搜索" @click="emit('close')"><AppIcon name="close" size="18" /></button>
      </header>
      <form class="source-search-bar" @submit.prevent="search()">
        <AppIcon name="search" size="18" />
        <input v-model="query" data-initial-focus placeholder="搜索书名或作者" aria-label="搜索在线书名或作者" />
        <button class="primary-button" :disabled="loading || !query.trim()">{{ loading ? '搜索中…' : '搜索' }}</button>
      </form>
      <p v-if="error" class="source-error" role="alert">{{ error }}</p>
      <div v-if="loading" class="source-empty" role="status"><span class="action-loading-spinner" aria-hidden="true"></span><strong>正在搜索…</strong></div>
      <div v-else-if="results.length" class="source-results">
        <article v-for="result in results" :key="result.id" class="source-result">
          <div class="source-cover" :style="result.cover_url ? { backgroundImage: `url(${result.cover_url})` } : undefined"></div>
          <div class="source-result-body">
            <div class="source-result-title"><div><h3>{{ result.title }}</h3><p>{{ result.author }}<span v-if="result.words"> · {{ result.words }} 字</span></p></div><button class="secondary-button" type="button" @click="emit('add', result)">加入书库</button></div>
            <p>{{ result.intro || '暂无简介' }}</p>
          </div>
        </article>
      </div>
      <div v-else class="source-empty"><AppIcon name="search" size="26" /><strong>{{ searched ? '没有找到匹配书籍' : '搜索你想读的书' }}</strong><span>{{ searched ? '换个书名或作者再试试。' : '本地文档请使用书库中的“导入文档”。' }}</span></div>
      <div v-if="results.length" class="source-pagination">
        <button type="button" :disabled="page === 1 || loading" @click="search(page - 1)">上一页</button><span>第 {{ page }} 页</span><button type="button" :disabled="!hasMore || loading" @click="search(page + 1)">下一页</button>
      </div>
      <details class="source-catalog">
        <summary class="source-catalog-head"><strong>书源状态</strong><span>{{ catalog.length ? catalog.length + ' 条' : '桌面版可查看' }}</span></summary>
        <div class="source-catalog-list"><div v-for="source in catalog" :key="source.name + source.url" class="source-catalog-row"><span class="source-status" :class="{ supported: source.supported }"></span><strong>{{ source.name }}</strong><span>{{ source.supported ? source.reason : '脚本型书源，待适配' }}</span></div></div>
      </details>
    </section>
  </div>
</template>
