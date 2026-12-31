<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef } from 'vue'
import AppIcon from './AppIcon.vue'
import type { CacheAction, CacheStatus } from '../composables/useSourceCache'
import type { ReadingState } from '../composables/useBookshelf'
import type { Book } from '../data/reader'

const props = defineProps<{ book: Book; state: ReadingState; favorite: boolean; tags: string[]; cache?: CacheStatus }>()
const emit = defineEmits<{ open: []; tag: [tag: string]; favorite: []; annotate: []; cache: [action: CacheAction]; export: [format: 'docx' | 'xlsx']; delete: [] }>()
const range = shallowRef<CacheAction>('all')
const downloading = computed(() => props.cache?.state === 'running' || props.cache?.state === 'queued')
const actions = ref<HTMLDetailsElement | null>(null)

function closeActions() {
  if (actions.value) actions.value.open = false
}

function handleOutsideClick(event: MouseEvent) {
  if (event.target instanceof Node && !actions.value?.contains(event.target)) closeActions()
}

function handleFocusOut(event: FocusEvent) {
  if (!actions.value?.contains(event.relatedTarget as Node | null)) closeActions()
}

function handleEscape(event: KeyboardEvent) {
  if (event.key !== 'Escape' || !actions.value?.open) return
  closeActions()
  actions.value.querySelector('summary')?.focus()
  event.stopPropagation()
}

onMounted(() => document.addEventListener('click', handleOutsideClick))
onBeforeUnmount(() => document.removeEventListener('click', handleOutsideClick))
</script>

<template>
  <article class="book-card" :aria-label="props.book.title">
    <button class="book-open" type="button" :aria-label="`${state !== 'unread' ? '继续阅读' : '开始阅读'}《${book.title}》`" @click="emit('open')">
      <span class="book-cover" :class="`cover-${book.title.charCodeAt(0) % 5}`" aria-hidden="true">
        <span class="cover-letter">{{ Array.from(book.title)[0] }}</span>
        <span class="cover-format">{{ book.sourceType === 'Demo' ? '示例' : book.sourceType === 'Source' ? '在线' : book.sourceType }}</span>
      </span>
      <span class="book-meta"><strong class="book-title" :title="book.title">{{ book.title }}</strong><span class="book-author" :title="book.author || '未知作者'">{{ book.author || '未知作者' }}</span><span class="book-chapters">{{ book.chapters.length }} 章</span></span>
    </button>
    <div v-if="cache" class="book-cache">
      <div class="cache-line">
        <span :title="cache.error">
          {{ cache.state === 'clearing' ? '清理中' : cache.state === 'failed' ? '下载中断' : cache.state === 'queued' ? '等待下载' : cache.state === 'running' ? '下载中' : cache.state === 'paused' ? '已暂停' : '已缓存' }}
          {{ cache.count }} / {{ book.chapters.length }} 章
        </span>
        <strong v-if="book.newChapters">新增 {{ book.newChapters }} 章</strong>
      </div>
      <div v-if="book.cachePlan" class="cache-line">
        <span>{{ book.cachePlan.txt ? 'TXT' : '缓存' }} {{ cache.completed }}/{{ book.cachePlan.end - book.cachePlan.start }}</span>
        <progress :value="cache.completed" :max="book.cachePlan.end - book.cachePlan.start" aria-label="本次缓存进度" />
        <button type="button" @click="emit('cache', downloading ? 'pause' : 'resume')">{{ downloading ? '暂停' : '继续下载' }}</button>
        <button type="button" @click="emit('cache', 'cancel')">取消</button>
      </div>
      <div v-else-if="cache.count < book.chapters.length && cache.state === 'idle'" class="cache-line">
        <select v-model="range" aria-label="缓存范围">
          <option value="all">全本</option><option value="next50">后续 50 章</option><option value="next100">后续 100 章</option>
        </select>
        <button type="button" @click="emit('cache', range)">离线缓存</button>
      </div>
    </div>
    <div v-if="tags.length" class="book-tags"><button v-for="tag in tags" :key="tag" type="button" :title="`按标签筛选：${tag}`" @click="emit('tag', tag)">{{ tag }}</button></div>
    <div class="book-footer">
      <div class="book-progress"><span>{{ state === 'finished' ? '已读完' : state === 'unread' ? '未开始' : book.currentPercent ? `已读 ${book.currentPercent}%` : '在读 · 不足 1%' }}</span><div class="progress-track" role="progressbar" :aria-label="`${book.title}阅读进度`" :aria-valuenow="book.currentPercent" aria-valuemin="0" aria-valuemax="100"><span :style="{ width: `${book.currentPercent}%` }"></span></div></div>
      <div class="book-actions">
        <button class="favorite-button" :class="{ active: favorite }" type="button" :aria-pressed="favorite" :aria-label="favorite ? '取消收藏' : '加入收藏'" :title="favorite ? '取消收藏' : '加入收藏'" @click="emit('favorite')"><AppIcon name="star" size="17" /></button>
        <details ref="actions" class="book-action-menu" @keydown="handleEscape" @focusout="handleFocusOut">
          <summary class="more-button" :aria-label="`《${book.title}》更多操作`" title="更多操作"><AppIcon name="more" size="18" /></summary>
          <div class="book-action-options" @click="closeActions">
            <button type="button" @click="emit('annotate')"><AppIcon name="edit" size="16" />标签与笔记</button>
            <button v-if="cache && !book.cachePlan" type="button" @click="emit('cache', 'txt')"><AppIcon name="download" size="16" />下载 TXT</button>
            <button v-if="cache?.count && !book.cachePlan" type="button" @click="emit('cache', 'clear')"><AppIcon name="trash" size="16" />清除缓存</button>
            <template v-if="book.contentStorage === 'tauri'">
              <button type="button" @click="emit('export', 'docx')"><AppIcon name="download" size="16" />导出 DOCX</button>
              <button type="button" @click="emit('export', 'xlsx')"><AppIcon name="download" size="16" />导出 XLSX</button>
            </template>
            <button class="book-delete" type="button" @click="emit('delete')"><AppIcon name="trash" size="16" />移除书籍</button>
          </div>
        </details>
      </div>
    </div>
  </article>
</template>
