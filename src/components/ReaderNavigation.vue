<script setup lang="ts">
import AppIcon from './AppIcon.vue'

defineProps<{ title: string; index: number; total: number; percent: number; busy: boolean }>()
defineEmits<{ move: [offset: number]; finish: [] }>()
</script>

<template>
  <footer class="reader-navigation">
    <span class="reading-meter" :style="{ width: percent + '%' }"></span>
    <button title="上一章 (Alt+←)" :disabled="index === 0" @click="$emit('move', -1)"><AppIcon name="arrow-left" size="15" />上一章</button>
    <span>{{ index + 1 }} / {{ total }} 章</span>
    <strong :title="title">{{ title }}</strong>
    <span>全书 {{ percent }}%</span>
    <button v-if="index < total - 1" title="下一章 (Alt+→)" @click="$emit('move', 1)">下一章<AppIcon name="arrow-right" size="15" /></button>
    <button v-else :disabled="busy" title="标为已读完并返回书库" @click="$emit('finish')">读完<AppIcon name="check" size="15" /></button>
  </footer>
</template>

<style scoped>
.reader-navigation { position: relative; display: flex; align-items: center; flex-shrink: 0; gap: 14px; padding: 0 10px; height: 40px; border-top: 1px solid var(--line); background: var(--surface); color: var(--text-muted); font-size: 12px; white-space: nowrap; font-variant-numeric: tabular-nums; }
.reading-meter { position: absolute; inset: -1px auto auto 0; height: 2px; background: var(--office-text); }
strong { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; text-align: center; font-weight: 500; color: var(--text); }
button { display: flex; align-items: center; justify-content: center; gap: 6px; min-width: 80px; height: 30px; border-radius: 4px; background: transparent; color: var(--office-text); font-size: 13px; }
button:hover:not(:disabled) { background: var(--office-muted); }
@media (max-width: 520px) { .reader-navigation { gap: 5px; padding-inline: 2px; } }
</style>
