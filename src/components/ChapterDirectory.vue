<script setup lang="ts">
import { computed, shallowRef, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import type { Book } from '../data/reader'

const props = defineProps<{ book: Book; selectedIndex: number; percent: number }>()
const emit = defineEmits<{ select: [index: number]; close: [] }>()
const filter = shallowRef('')
const list = shallowRef<HTMLElement | null>(null)
const visibleChapters = computed(() => {
  const needle = filter.value.trim().toLocaleLowerCase()
  const chapters = props.book.chapters
  if (!needle) return chapters
  const numbered = /^\d+$/.test(needle) ? chapters[Number(needle) - 1] : undefined
  const matches = chapters.filter(chapter => chapter !== numbered && chapter.title.toLocaleLowerCase().includes(needle))
  return numbered ? [numbered, ...matches] : matches
})
function choose(index: number) {
  filter.value = ''
  emit('select', index)
  if (window.innerWidth <= 900) emit('close')
}
watch([list, () => props.selectedIndex, filter], () => {
  if (!list.value) return
  if (filter.value) list.value.scrollTop = 0
  else list.value.querySelector('.active')?.scrollIntoView({ block: 'nearest' })
}, { flush: 'post' })
</script>

<template>
  <aside id="chapter-directory" class="chapter-sidebar" aria-label="章节目录">
    <div class="chapter-heading"><span>章节目录</span><small>{{ book.chapters.length }} 章</small><button class="chapter-close" type="button" aria-label="关闭章节目录" @click="emit('close')"><AppIcon name="close" size="14" /></button></div>
    <div class="chapter-search-field">
      <AppIcon name="search" size="14" />
      <input v-model="filter" placeholder="章节名或序号，回车跳转" aria-label="筛选章节"
        @keydown.enter="!$event.isComposing && filter.trim() && visibleChapters.length && choose(visibleChapters[0].index)"
        @keydown.esc.stop="filter ? filter = '' : emit('close')" />
    </div>
    <div ref="list" class="chapter-list">
      <button v-for="chapter in visibleChapters" :key="chapter.id" type="button" :class="{ active: chapter.index === selectedIndex }" :aria-current="chapter.index === selectedIndex ? 'location' : undefined" @click="choose(chapter.index)">
        <span>{{ String(chapter.index + 1).padStart(2, '0') }}</span><strong>{{ chapter.title }}</strong>
      </button>
      <p v-if="!visibleChapters.length" class="chapter-empty">没有匹配章节</p>
    </div>
    <div class="reader-side-foot"><div><span>全书进度</span><strong>{{ percent }}%</strong></div><div class="progress-track"><span :style="{ width: percent + '%' }"></span></div></div>
  </aside>
</template>
