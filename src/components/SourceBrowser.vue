<script setup lang="ts">
import { computed, onBeforeUnmount, ref, shallowRef, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import SourceCatalog from './SourceCatalog.vue'
import type { SourceLibrary } from '../data/sourceLibrary'
import { useDialogFocus } from '../composables/useDialogFocus'
import { invokeCommand, isTauriRuntime, type SourceChapter, type SourceSearchBook } from '../data/tauri'
import type { Book, ReaderSettings } from '../data/reader'

const mode = defineModel<ReaderSettings['sourceMode']>('mode', { required: true })
const props = defineProps<{ books: Book[]; library: SourceLibrary; report: string; busy: boolean }>()
const emit = defineEmits<{ close: []; import: []; clear: []; open: [book: Book]; add: [book: SourceSearchBook, chapters: SourceChapter[]] }>()
const panel = ref<HTMLElement | null>(null)
const query = shallowRef('')
const onlineResults = shallowRef<SourceSearchBook[]>([])
const desktop = isTauriRuntime()
const addingId = shallowRef<string>()
const page = shallowRef(1)
const showList = shallowRef(!!props.report && props.library.books.length > 0)
const existingIds = computed(() => new Set(props.books.map(book => book.sourceId)))
const matches = computed(() => {
  const needle = query.value.trim().toLowerCase()
  return props.library.books.filter(book => (book.title + ' ' + book.author).toLowerCase().includes(needle))
})
const results = computed(() => showList.value ? matches.value.slice((page.value - 1) * 10, page.value * 10) : onlineResults.value)
const onlineHasMore = shallowRef(false)
const hasMore = computed(() => showList.value ? matches.value.length > page.value * 10 : onlineHasMore.value)
const loading = shallowRef(false)
const searched = shallowRef(false)
const error = shallowRef('')
let version = 0
let submittedQuery = ''
useDialogFocus(panel, () => emit('close'))

watch(() => props.library, library => {
  showList.value = library.books.length > 0
  query.value = ''
})
watch([query, showList, mode, () => props.library], () => {
  version += 1
  addingId.value = undefined
  onlineResults.value = []
  error.value = ''
  loading.value = false
  searched.value = false
  onlineHasMore.value = false
  page.value = 1
})

async function search(nextPage = 1) {
  if (showList.value) { page.value = nextPage; return }
  const needle = nextPage === 1 ? query.value.trim() : submittedQuery
  if (!needle || loading.value || addingId.value) return
  if (!desktop) {
    error.value = '请在桌面版中搜索在线书源。'
    return
  }
  const request = ++version
  loading.value = true
  error.value = ''
  try {
    const next = await invokeCommand<SourceSearchBook[]>('source_search', { query: needle, page: nextPage, mode: mode.value }) ?? []
    if (request !== version) return
    searched.value = true
    submittedQuery = needle
    if (!next.length && nextPage > 1) {
      onlineHasMore.value = false
      error.value = '已经是最后一页'
      return
    }
    onlineResults.value = next
    page.value = nextPage
    onlineHasMore.value = next.length >= 10
  } catch (reason) {
    if (request === version) error.value = reason instanceof Error ? reason.message : String(reason)
  } finally {
    if (request === version) loading.value = false
  }
}

async function addBook(book: SourceSearchBook) {
  const existing = props.books.find(entry => entry.sourceId === book.id)
  if (existing) { emit('open', existing); return }
  if (!desktop) { error.value = '请在桌面版中加载在线目录。'; return }
  const request = ++version
  addingId.value = book.id
  error.value = ''
  try {
    const chapters = await invokeCommand<SourceChapter[]>('source_chapters', { bookId: book.id, mode: mode.value })
    if (request !== version) return
    if (!chapters?.length) throw new Error('书源没有返回目录')
    emit('add', book, chapters)
  } catch (reason) {
    if (request === version) error.value = reason instanceof Error ? reason.message : String(reason)
  } finally {
    if (request === version) addingId.value = undefined
  }
}

onBeforeUnmount(() => { version += 1 })
</script>

<template>
  <div class="source-overlay" role="presentation" @click.self="emit('close')">
    <section ref="panel" class="source-panel" role="dialog" aria-modal="true" aria-labelledby="source-title" :aria-busy="loading || !!addingId">
      <header class="source-panel-head">
        <div><h2 id="source-title">书源搜索</h2><p>按书名或作者搜索七猫，或拖入 JSON 书源和书单。</p></div>
        <button type="button" class="secondary-button source-import" :disabled="busy" @click="emit('import')"><AppIcon name="upload" size="16" />导入 JSON</button>
        <button class="source-close" type="button" aria-label="关闭书源搜索" @click="emit('close')"><AppIcon name="close" size="18" /></button>
      </header>
      <div v-if="library.books.length" class="source-tabs">
        <button type="button" :aria-pressed="!showList" @click="showList = false">在线搜索</button>
        <button type="button" :aria-pressed="showList" @click="showList = true">导入的书单 · {{ library.books.length }}</button>
      </div>
      <form class="source-search-bar" @submit.prevent="search()">
        <AppIcon name="search" size="18" />
        <input v-model="query" data-initial-focus :placeholder="showList ? '在书单中筛选书名或作者' : '搜索书名或作者'" aria-label="搜索在线书名或作者" />
        <button v-if="!showList" class="primary-button" :disabled="loading || !!addingId || !query.trim()">{{ loading ? '搜索中…' : '搜索' }}</button>
      </form>
      <p v-if="report" class="source-report" role="status">{{ report }}</p>
      <p v-if="error" class="source-error" role="alert">{{ error }}</p>
      <div v-if="loading" class="source-empty" role="status"><span class="action-loading-spinner" aria-hidden="true"></span><strong>正在搜索…</strong></div>
      <div v-else-if="results.length" class="source-results">
        <article v-for="result in results" :key="result.id" class="source-result">
          <div class="source-cover" aria-hidden="true" :style="result.cover_url ? { backgroundImage: `url(${result.cover_url})` } : undefined">
            <span v-if="!result.cover_url">{{ Array.from(result.title)[0] }}</span>
          </div>
          <div class="source-result-body">
            <div class="source-result-title">
              <div><h3>{{ result.title }}</h3><p>{{ result.author }}<span v-if="result.words"> · {{ result.words }} 字</span></p></div>
              <button class="secondary-button" type="button" :disabled="busy || !!addingId" @click="addBook(result)">
                {{ addingId === result.id ? '加载目录…' : existingIds.has(result.id) ? '打开阅读' : '加入书库' }}
              </button>
            </div>
            <p v-if="result.intro">{{ result.intro }}</p>
          </div>
        </article>
      </div>
      <div v-else-if="!error && (!library.sources.length || searched || showList)" class="source-empty"><AppIcon name="search" size="26" /><strong>{{ searched || showList ? '没有找到匹配书籍' : '搜索你想读的书' }}</strong><span>{{ searched || showList ? '换个书名或作者再试试。' : '加入书库后，按需读取章节。' }}</span></div>
      <div v-if="results.length && (page > 1 || hasMore)" class="source-pagination">
        <button type="button" :disabled="page === 1 || loading || !!addingId" @click="search(page - 1)">上一页</button><span>第 {{ page }} 页</span><button type="button" :disabled="!hasMore || loading || !!addingId" @click="search(page + 1)">下一页</button>
      </div>
      <SourceCatalog v-model:mode="mode" :busy="busy" :sources="library.sources" :has-books="!!library.books.length" @clear="emit('clear')" />
    </section>
  </div>
</template>
