<script setup lang="ts">
import { computed } from 'vue'
import type { CacheStatus } from '../composables/useSourceCache'
import type { ReaderMode, ReaderSettings } from '../data/reader'
import AppIcon from './AppIcon.vue'
import WindowControls from './WindowControls.vue'

const settings = defineModel<ReaderSettings>({ required: true })
const directory = defineModel<boolean>('directory', { required: true })
const props = defineProps<{ title: string; favorite: boolean; hasQuote: boolean; cache?: CacheStatus }>()
const downloading = computed(() => props.cache?.state === 'running' || props.cache?.state === 'queued')
const downloadAction = computed(() => downloading.value ? 'pause' : props.cache?.state === 'idle' ? 'txt' : 'resume')
const emit = defineEmits<{
  back: []; mode: [mode: ReaderMode]; search: []; annotate: []; favorite: []; share: []; download: [action: 'pause' | 'resume' | 'txt']
}>()
const excel = computed(() => settings.value.readerMode === 'excel')
const fonts = ['宋体', '微软雅黑', '等线', '黑体', '楷体']
const alignments = { left: '左对齐', center: '居中', right: '右对齐', justify: '两端对齐' } as const
const scales = { small: '小号', medium: '标准', large: '大号' }
const sizes = Object.keys(scales) as ReaderSettings['fontScale'][]
const sizeIndex = computed(() => excel.value ? settings.value.excelFontSize - 10 : sizes.indexOf(settings.value.fontScale))
function adjustSize(delta: number) {
  if (excel.value) settings.value.excelFontSize += delta
  else settings.value.fontScale = sizes[sizeIndex.value + delta]
}
function toggleDirectory() {
  directory.value = settings.value.compactMode || !directory.value
  settings.value.compactMode = false
}
</script>

<template>
  <header class="reader-titlebar" data-tauri-drag-region>
    <div class="title-left" data-tauri-drag-region>
      <button title="返回书库" @click="emit('back')">‹ 书库</button>
      <strong :title="title" data-tauri-drag-region>{{ title }}</strong>
    </div>
    <div class="reader-modes" role="group" aria-label="阅读模式">
      <button :aria-pressed="!excel" @click="emit('mode', 'word')">Word</button>
      <button :aria-pressed="excel" @click="emit('mode', 'excel')">Excel</button>
      <button aria-controls="chapter-directory" :aria-expanded="directory && !settings.compactMode" @click="toggleDirectory">目录</button>
      <button title="检索本书 (Ctrl+F)" aria-label="检索本书" @click="emit('search')"><AppIcon name="search" /><span>查找</span></button>
    </div>
    <div class="title-right" data-tauri-drag-region>
      <button :title="settings.compactMode ? '退出紧凑阅读 (Esc)' : '紧凑阅读'" :aria-pressed="settings.compactMode" @click="settings.compactMode = !settings.compactMode">
        <AppIcon :name="settings.compactMode ? 'minimize' : 'maximize'" size="16" />
      </button>
      <button class="reader-share" title="分享本章" @click="emit('share')"><AppIcon name="share" size="16" /><span>分享本章</span></button>
      <WindowControls />
    </div>
  </header>
  <div v-if="!settings.compactMode || hasQuote" class="reader-ribbon" :class="excel ? 'excel-ribbon' : 'word-ribbon'">
    <div class="ribbon-group">
      <template v-if="excel">
        <select v-model="settings.excelFontFamily" aria-label="字体"><option v-for="font in fonts" :key="font">{{ font }}</option></select>
        <select v-model.number="settings.excelFontSize" aria-label="字号"><option v-for="n in 15" :key="n" :value="n + 9">{{ n + 9 }}</option></select>
      </template>
      <template v-else>
        <select v-model="settings.wordFontFamily" aria-label="字体"><option value="">正文</option><option v-for="font in fonts" :key="font">{{ font }}</option></select>
        <select v-model="settings.fontScale" aria-label="Word 正文字号"><option v-for="(name, value) in scales" :key="value" :value="value">{{ name }}</option></select>
      </template>
      <button title="增大字号" aria-label="增大字号" :disabled="sizeIndex === (excel ? 14 : 2)" @click="adjustSize(1)">A+</button>
      <button title="减小字号" aria-label="减小字号" :disabled="sizeIndex === 0" @click="adjustSize(-1)">A−</button>
    </div>
    <div class="ribbon-group formatting" role="group" aria-label="正文样式">
      <button title="加粗" aria-label="加粗" :aria-pressed="settings.textBold" @click="settings.textBold = !settings.textBold"><b>B</b></button>
      <button title="倾斜" aria-label="倾斜" :aria-pressed="settings.textItalic" @click="settings.textItalic = !settings.textItalic"><i>I</i></button>
      <button title="下划线" aria-label="下划线" :aria-pressed="settings.textUnderline" @click="settings.textUnderline = !settings.textUnderline"><u>U</u></button>
    </div>
    <div class="ribbon-group alignment" role="group" aria-label="正文对齐">
      <button v-for="(label, key) in alignments" :key="key" :aria-pressed="settings.textAlign === key" :title="label" :aria-label="label" @click="settings.textAlign = key"><AppIcon :name="`align-${key}`" size="16" /></button>
    </div>
    <div class="ribbon-group actions">
      <button :class="{ 'quote-action': hasQuote }" :title="hasQuote ? '为选中文字添加笔记' : '标签与笔记'" @mousedown.prevent @click="emit('annotate')">
        <AppIcon name="edit" />{{ hasQuote ? '摘录笔记' : '笔记' }}
      </button>
      <button class="reader-favorite" :title="favorite ? '取消收藏' : '加入收藏'" :aria-pressed="favorite" @click="emit('favorite')"><AppIcon name="star" /><span>{{ favorite ? '已收藏' : '收藏' }}</span></button>
      <button v-if="cache" :title="downloadAction === 'txt' ? '下载 TXT' : '已缓存 ' + cache.count + ' 章'" @click="emit('download', downloadAction)"><AppIcon name="download" /><span>{{ downloading ? '暂停' : downloadAction === 'txt' ? '下载' : '续传' }}</span></button>
      <button :title="settings.colorTheme === 'light' ? '切换深色' : '切换浅色'" @click="settings.colorTheme = settings.colorTheme === 'light' ? 'dark' : 'light'"><AppIcon :name="settings.colorTheme === 'light' ? 'moon' : 'sun'" /><span>{{ settings.colorTheme === 'light' ? '深色' : '浅色' }}</span></button>
    </div>
  </div>
</template>

<style scoped>
.reader-titlebar, .reader-ribbon, .reader-modes, .title-left, .title-right, .ribbon-group, button { display: flex; align-items: center; gap: 5px; }
.reader-titlebar, .reader-ribbon { flex-shrink: 0; padding: 0 12px; font-size: 13px; white-space: nowrap; }
.reader-titlebar { height: 40px; color: var(--text); }
.title-left, .title-right { flex: 1; min-width: 0; }
.title-right { justify-content: flex-end; }
strong { overflow: hidden; text-overflow: ellipsis; border-left: 1px solid var(--line-strong); padding-left: 14px; font-weight: 500; }
button { height: 28px; flex-shrink: 0; justify-content: center; padding: 0 8px; border-radius: 4px; background: transparent; color: inherit; }
button:hover:not(:disabled), button[aria-expanded=true], button[aria-pressed=true], .quote-action { background: var(--office-muted); color: var(--office-text); }
.reader-modes { gap: 12px; font-size: 14px; }
.reader-modes button[aria-pressed=true] { position: relative; color: var(--office-text); font-weight: 700; background: none; }
.reader-modes button[aria-pressed=true]::after { content: ''; position: absolute; bottom: -2px; inset-inline: 8px; height: 3px; border-radius: 2px; background: currentColor; }
.reader-share, .reader-share:hover:not(:disabled) { color: white; background: var(--office); height: 25px; font-size: 12px; }
.reader-share:hover { filter: brightness(1.12); }
.reader-ribbon { justify-content: center; height: 56px; margin: 0 12px 7px; border: 1px solid var(--line); border-radius: 8px; color: var(--text); background: var(--surface); box-shadow: 0 1px 3px rgb(0 0 0 / .10); }
.ribbon-group { gap: 2px; padding-inline: 8px; }
.ribbon-group + .ribbon-group { border-left: 1px solid var(--line); }
.reader-ribbon select { height: 28px; border: 1px solid var(--line-strong); border-radius: 4px; padding: 0 6px; color: inherit; background: var(--surface); }
.reader-ribbon select:first-child { width: 120px; }
.formatting button, .alignment button { width: 29px; padding: 0; font-size: 14px; }
.reader-favorite[aria-pressed=true] svg { fill: #d99e32; color: #d99e32; }
@media (max-width: 1000px), (max-height: 580px) {
  .reader-ribbon { height: 43px; border-radius: 0; margin: 0; padding-inline: 4px; gap: 0; }
  .reader-ribbon select:first-child { width: 90px; }
  .ribbon-group { padding-inline: 5px; }
  .actions span, .title-right span, .reader-modes span { display: none; }
  .reader-modes { gap: 3px; }
}
@media (max-width: 820px) {
  .reader-titlebar { padding-inline: 4px; }
  .reader-titlebar, .title-right { gap: 1px; }
  button { padding-inline: 5px; }
  .formatting button, .alignment button { width: 24px; }
  .reader-ribbon { justify-content: safe center; overflow-x: auto; }
  strong { padding-left: 6px; }
  .reader-modes { font-size: 13px; }
}
@media (max-width: 550px) { .reader-titlebar .window-controls { display: none; } }
</style>
