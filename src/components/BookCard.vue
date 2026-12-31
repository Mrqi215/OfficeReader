<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import AppIcon from './AppIcon.vue'
import type { ReadingState } from '../composables/useBookshelf'
import type { Book } from '../data/reader'

const props = defineProps<{ book: Book; state: ReadingState; favorite: boolean; tags: string[] }>()
const emit = defineEmits<{ open: []; tag: [tag: string]; favorite: []; annotate: []; download: []; export: [format: 'docx' | 'xlsx']; delete: [] }>()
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
    <div v-if="tags.length" class="book-tags"><button v-for="tag in tags" :key="tag" type="button" :title="`按标签筛选：${tag}`" @click="emit('tag', tag)">{{ tag }}</button></div>
    <div class="book-footer">
      <div class="book-progress"><span>{{ state === 'finished' ? '已读完' : state === 'unread' ? '未开始' : book.currentPercent ? `已读 ${book.currentPercent}%` : '在读 · 不足 1%' }}</span><div class="progress-track" role="progressbar" :aria-label="`${book.title}阅读进度`" :aria-valuenow="book.currentPercent" aria-valuemin="0" aria-valuemax="100"><span :style="{ width: `${book.currentPercent}%` }"></span></div></div>
      <div class="book-actions">
        <button class="favorite-button" :class="{ active: favorite }" type="button" :aria-pressed="favorite" :aria-label="favorite ? '取消收藏' : '加入收藏'" :title="favorite ? '取消收藏' : '加入收藏'" @click="emit('favorite')"><AppIcon name="star" size="17" /></button>
        <details ref="actions" class="book-action-menu" @keydown="handleEscape" @focusout="handleFocusOut">
          <summary class="more-button" :aria-label="`《${book.title}》更多操作`" title="更多操作"><AppIcon name="more" size="18" /></summary>
          <div class="book-action-options" @click="closeActions">
            <button type="button" @click="emit('annotate')"><AppIcon name="edit" size="16" />标签与笔记</button>
            <button v-if="book.sourceType === 'Source'" type="button" @click="emit('download')"><AppIcon name="download" size="16" />下载 TXT</button>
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
