<script setup lang="ts">
const props = withDefaults(defineProps<{ name: string; size?: number | string }>(), { size: 18 })
</script>

<template>
  <svg class="app-icon" :width="props.size" :height="props.size" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path v-if="name === 'open-book'" d="M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14" />
    <path v-else-if="name === 'align-left'" d="M3 5h18M3 10h11M3 15h18M3 20h11" />
    <path v-else-if="name === 'align-right'" d="M3 5h18M10 10h11M3 15h18M10 20h11" />
    <path v-else-if="name === 'align-center'" d="M3 5h18M7 10h10M3 15h18M7 20h10" />
    <path v-else-if="name === 'align-justify'" d="M3 5h18M3 10h18M3 15h18M3 20h18" />
    <path v-else-if="name === 'share'" d="M4 19q1-12 10-12V3l7 7-7 7v-4q-6 0-10 6Z" />
    <path v-else-if="name === 'maximize'" d="M8 3H3v5m13-5h5v5M3 16v5h5m13-5v5h-5" />
    <path v-else-if="name === 'minimize'" d="M3 8h5V3m13 5h-5V3M8 21v-5H3m13 5v-5h5" />
    <path v-else-if="name === 'library'" d="M4 5.5A1.5 1.5 0 0 1 5.5 4H20v14H5.5A1.5 1.5 0 0 0 4 19.5v-14ZM4 19.5A1.5 1.5 0 0 0 5.5 21H20M8 8h8M8 11h8" />
    <path v-else-if="name === 'book'" d="M5 4.5A2.5 2.5 0 0 1 7.5 2H20v17H7.5A2.5 2.5 0 0 0 5 21.5v-17ZM5 4.5v17M9 6h7M9 9h7" />
    <path v-else-if="name === 'settings'" d="M12 15.2A3.2 3.2 0 1 0 12 8.8a3.2 3.2 0 0 0 0 6.4Zm7.3-3.2a7.3 7.3 0 0 0-.1-1.2l2-1.5-2-3.4-2.3.9a7.6 7.6 0 0 0-2-1.2L14.6 3h-4l-.3 2.6a7.6 7.6 0 0 0-2 1.2L6 5.9 4 9.3l2 1.5a7.3 7.3 0 0 0-.1 1.2l-2 1.5 2 3.4 2.3-.9a7.6 7.6 0 0 0 2 1.2l.3 2.6h4l.3-2.6a7.6 7.6 0 0 0 2-1.2l2.3.9 2-3.4-2-1.5c.1-.4.1-.8.1-1.2Z" />
    <path v-else-if="name === 'star'" d="m12 3 2.8 5.7 6.3.9-4.5 4.4 1.1 6.2-5.7-3-5.7 3 1.1-6.2L3.2 9.6l6.3-.9L12 3Z" />
    <path v-else-if="name === 'edit'" d="m15 5 4 4M4 20l4.5-1L20 7.5 16.5 4 5 15.5 4 20Z" />
    <path v-else-if="name === 'plus'" d="M12 5v14M5 12h14" />
    <path v-else-if="name === 'search'" d="m20 20-4.1-4.1m1.1-4.4a5.5 5.5 0 1 1-11 0 5.5 5.5 0 0 1 11 0Z" />
    <path v-else-if="name === 'chevron'" d="m9 18 6-6-6-6" />
    <path v-else-if="name === 'back'" d="m15 18-6-6 6-6" />
    <path v-else-if="name === 'upload'" d="M12 16V4m0 0L7 9m5-5 5 5M5 20h14" />
    <path v-else-if="name === 'download'" d="M12 4v11m0 0 4-4m-4 4-4-4M5 19h14" />
    <path v-else-if="name === 'more'" d="M5 12h.01M12 12h.01M19 12h.01" />
    <path v-else-if="name === 'close'" d="m6 6 12 12M18 6 6 18" />
    <path v-else-if="name === 'sun'" d="M12 3v2m0 14v2M5.6 5.6 7 7m10 10 1.4 1.4M3 12h2m14 0h2M5.6 18.4 7 17m10-10 1.4-1.4M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z" />
    <path v-else-if="name === 'moon'" d="M20 15.2A8.3 8.3 0 0 1 8.8 4 8.4 8.4 0 1 0 20 15.2Z" />
    <path v-else-if="name === 'list'" d="M5 6h.01M9 6h10M5 12h.01M9 12h10M5 18h.01M9 18h10" />
    <path v-else-if="name === 'grid'" d="M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z" />
    <path v-else-if="name === 'arrow-left'" d="M19 12H5m7 7-7-7 7-7" />
    <path v-else-if="name === 'arrow-right'" d="M5 12h14m-7-7 7 7-7 7" />
    <path v-else-if="name === 'check'" d="m5 12 4 4L19 6" />
    <path v-else-if="name === 'trash'" d="M4 7h16M10 11v6m4-6v6M6 7l1 14h10l1-14M9 7V4h6v3" />
    <path v-else d="M12 4v16M4 12h16" />
  </svg>
</template>
