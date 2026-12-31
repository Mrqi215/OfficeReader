<script setup lang="ts">
import type { ReadingState, SortOrder } from '../composables/useBookshelf'
import AppIcon from './AppIcon.vue'

const props = defineProps<{ count: number; visibleCount: number; availableTags: string[] }>()
const emit = defineEmits<{ import: []; browse: []; reset: [] }>()
const query = defineModel<string>('query', { required: true })
const favoriteOnly = defineModel<boolean>('favoriteOnly', { required: true })
const tagFilter = defineModel<string>('tagFilter', { required: true })
const stateFilter = defineModel<ReadingState | 'all'>('stateFilter', { required: true })
const states = { all: '全部', reading: '在读', unread: '未读', finished: '已读完' } as const
const sortBy = defineModel<SortOrder>('sortBy', { required: true })
const libraryView = defineModel<'grid' | 'list'>('libraryView', { required: true })
</script>

<template>
  <header class="library-heading">
    <div class="library-title"><h1>我的书库</h1><span>{{ query || favoriteOnly || tagFilter || stateFilter !== 'all' ? `${props.visibleCount} / ${props.count} 本` : `${props.count} 本` }}</span></div>
    <div class="heading-actions">
      <button class="secondary-button" type="button" @click="emit('browse')"><AppIcon name="search" size="16" />书源搜索</button>
      <button class="primary-button" type="button" title="点击选择或拖入 TXT、Markdown、HTML、EPUB、DOCX、XLSX 和 JSON 书源" @click="emit('import')"><AppIcon name="plus" size="17" />导入文档</button>
    </div>
  </header>
  <slot />
  <div class="library-toolbar">
    <div class="reading-states" role="group" aria-label="阅读状态">
      <button v-for="(label, state) in states" :key="state" type="button" :aria-pressed="stateFilter === state" @click="stateFilter = state">{{ label }}</button>
    </div>
    <div class="toolbar-right">
      <button class="favorite-filter" :class="{ active: favoriteOnly }" :aria-pressed="favoriteOnly" type="button" @click="favoriteOnly = !favoriteOnly"><AppIcon name="star" size="15" />收藏</button>
      <select v-if="props.availableTags.length" v-model="tagFilter" aria-label="按标签筛选"><option value="">全部标签</option><option v-for="tag in props.availableTags" :key="tag" :value="tag">{{ tag }}</option></select>
      <select v-model="sortBy" aria-label="排序"><option value="recent">最近阅读</option><option value="added">最近加入</option><option value="title">按书名</option><option value="progress">阅读进度</option></select>
      <div class="view-switch" role="group" aria-label="书库视图">
        <button class="view-toggle" :class="{ active: libraryView === 'grid' }" :aria-pressed="libraryView === 'grid'" aria-label="网格视图" type="button" @click="libraryView = 'grid'"><AppIcon name="grid" size="16" /></button>
        <button class="view-toggle" :class="{ active: libraryView === 'list' }" :aria-pressed="libraryView === 'list'" aria-label="列表视图" type="button" @click="libraryView = 'list'"><AppIcon name="list" size="16" /></button>
      </div>
    </div>
  </div>
  <div v-if="favoriteOnly || tagFilter" class="library-active-filters">
    <span v-if="favoriteOnly">已收藏</span><span v-if="tagFilter">{{ tagFilter }}</span>
    <button type="button" @click="emit('reset')">清除筛选</button>
  </div>
</template>
