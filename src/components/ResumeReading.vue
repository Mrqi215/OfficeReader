<script setup lang="ts">
import type { Book } from '../data/reader'
import AppIcon from './AppIcon.vue'

defineProps<{ book: Book; chapterIndex: number }>()
defineEmits<{ resume: [] }>()
</script>

<template>
  <button class="resume-reading" type="button" :aria-label="`${book.currentPercent === 100 ? '回到末章' : '继续阅读'}：${book.title} · ${book.chapters[chapterIndex].title}`" @click="$emit('resume')">
    <span class="resume-title">{{ book.title }}</span>
    <span class="resume-position">{{ book.chapters[chapterIndex].title }} · 已读 {{ book.currentPercent }}%</span>
    <span class="resume-action">{{ book.currentPercent === 100 ? '回到末章' : '继续阅读' }}<AppIcon name="arrow-right" size="16" /></span>
  </button>
</template>

<style scoped>
.resume-reading {
  display: flex; flex-direction: column; align-items: flex-start; width: 100%; position: relative;
  margin: 0 0 24px; padding: 24px 30px; border-radius: 12px; text-align: left; color: #163c50;
  background: #d9eceb url('../assets/lake.svg') right center / auto 100% no-repeat;
}
.resume-title, .resume-position { max-width: 55%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.resume-title { font: 600 26px/1.35 var(--font-reading); }
.resume-position { margin-top: 5px; font-size: 13px; }
.resume-action { display: inline-flex; gap: 12px; align-items: center; margin-top: 18px; padding: 8px 14px; border-radius: 6px; background: var(--navy); color: white; font-size: 13px; }
.resume-reading:hover .resume-action { background: var(--navy-dark); }
.dark .resume-reading { color: #fff; background-color: #1c4153; background-image: linear-gradient(90deg,#1c4153 35%, #15395052),url('../assets/lake.svg'); background-size: 100% 100%, auto 100%; }
.dark .resume-action { background: #d9eceb; color: #163c50; }
.dark .resume-reading:hover .resume-action { background: white; }
@container library (max-width: 870px) {
  .resume-reading { background-size: 100% 100%; }
  .dark .resume-reading { background-size: 100% 100%; }
}
@container library (max-width: 680px) {
  .resume-reading { padding: 14px 18px; margin-bottom: 14px; }
  .resume-title { font-size: 20px; }
  .resume-action { margin-top: 10px; padding: 5px 10px; }
}
@media (max-height: 580px) {
  .resume-reading { padding-block: 12px; margin-bottom: 14px; }
  .resume-title { font-size: 19px; }
  .resume-position { margin-top: 2px; }
  .resume-action { position: absolute; right: 14px; top: 50%; transform: translateY(-50%); margin: 0; }
}
</style>
