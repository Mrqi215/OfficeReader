<script setup lang="ts">
import { computed, shallowRef } from 'vue'
import AppIcon from './AppIcon.vue'
import type { Book } from '../data/reader'

const props = defineProps<{ book: Book; selectedIndex: number; percent: number }>()
const emit = defineEmits<{ select: [index: number] }>()
const filter = shallowRef('')
const visibleChapters = computed(() => {
  const needle = filter.value.trim().toLocaleLowerCase()
  return props.book.chapters.filter((chapter) => !needle || chapter.title.toLocaleLowerCase().includes(needle))
})
</script>

<template>
  <aside id="chapter-directory" class="chapter-sidebar" aria-label="章节目录">
    <div class="chapter-heading"><span>章节目录</span><small>{{ book.chapters.length }} 章</small></div>
    <div class="chapter-search-field"><AppIcon name="search" size="14" /><input v-model="filter" placeholder="筛选章节" aria-label="筛选章节" /></div>
    <div class="chapter-list">
      <button v-for="chapter in visibleChapters" :key="chapter.id" type="button" :class="{ active: chapter.index === selectedIndex }" @click="emit('select', chapter.index)">
        <span>{{ String(chapter.index + 1).padStart(2, '0') }}</span><strong>{{ chapter.title }}</strong>
      </button>
      <p v-if="!visibleChapters.length" class="chapter-empty">没有匹配章节</p>
    </div>
    <div class="reader-side-foot"><div><span>全书进度</span><strong>{{ percent }}%</strong></div><div class="progress-track"><span :style="{ width: percent + '%' }"></span></div></div>
  </aside>
</template>
