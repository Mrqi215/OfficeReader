<script setup lang="ts">
import { ref, shallowRef, watch } from 'vue'
import type { ReaderSettings } from '../data/reader'
import type { ShortcutDefinition } from '../data/tauri'

const settings = defineModel<ReaderSettings>({ required: true })
const props = defineProps<{
  shortcuts: ShortcutDefinition[]
  saveShortcut: (shortcut: ShortcutDefinition) => Promise<ShortcutDefinition | undefined>
}>()
const emit = defineEmits<{ backup: []; restore: []; resetShortcuts: [] }>()
const drafts = ref<ShortcutDefinition[]>([])
const saving = shallowRef('')
const shortcutLabels: Record<string, string> = {
  'toggle-window': '老板键：显示 / 隐藏窗口',
  'toggle-compact': '切换紧凑阅读',
  'search-book': '检索本书',
  'mode-word': '切换 Word 模式',
  'mode-excel': '切换 Excel 模式',
}
const keyboardHelp = [
  ['搜索书库 / 检索本书', 'Ctrl F'], ['书库与阅读页切换', 'Ctrl Alt Space'], ['上一章 / 下一章', 'Alt ← / →'],
  ['保存新笔记', 'Ctrl Enter'], ['切换 Word 模式', 'Ctrl Alt 1'], ['切换 Excel 模式', 'Ctrl Alt 2'],
]
watch(() => props.shortcuts, (values) => { drafts.value = values.map((value) => ({ ...value })) }, { deep: true, immediate: true })

function update<K extends keyof ReaderSettings>(key: K, value: ReaderSettings[K]) {
  settings.value = { ...settings.value, [key]: value }
}

async function save(draft: ShortcutDefinition) {
  if (saving.value) return
  saving.value = draft.action
  try {
    const updated = await props.saveShortcut({ ...draft })
    if (!updated) {
      const original = props.shortcuts.find((entry) => entry.action === draft.action)
      if (original) Object.assign(draft, original)
    }
  } finally {
    saving.value = ''
  }
}
</script>

<template>
  <section class="page settings-page">
    <header class="settings-heading"><h1>阅读设置</h1><p>调整阅读外观、窗口与本地数据。</p></header>
    <div class="settings-grid">
      <section class="settings-card">
        <div class="settings-card-heading"><h2>阅读外观</h2></div>
        <label class="setting-row"><span><strong>默认阅读模式</strong><small>打开书籍时使用的页面外观</small></span><select :value="settings.readerMode" @change="update('readerMode', ($event.target as HTMLSelectElement).value as ReaderSettings['readerMode'])"><option value="word">Word 阅读</option><option value="excel">Excel 阅读</option></select></label>
        <label class="setting-row"><span><strong>Word 正文字号</strong><small>Excel 字号在工作表工具栏中调整</small></span><select :value="settings.fontScale" @change="update('fontScale', ($event.target as HTMLSelectElement).value as ReaderSettings['fontScale'])"><option value="small">小号</option><option value="medium">标准</option><option value="large">大号</option></select></label>
        <label class="setting-row"><span><strong>颜色主题</strong></span><select :value="settings.colorTheme" @change="update('colorTheme', ($event.target as HTMLSelectElement).value as ReaderSettings['colorTheme'])"><option value="light">浅色</option><option value="dark">深色</option></select></label>
        <label class="setting-row"><span><strong>紧凑阅读</strong><small>阅读时隐藏目录和工具栏，按 Esc 退出</small></span><input :checked="settings.compactMode" type="checkbox" role="switch" @change="update('compactMode', ($event.target as HTMLInputElement).checked)" /></label>
      </section>
      <section class="settings-card">
        <div class="settings-card-heading"><h2>窗口与保存</h2></div>
        <label class="setting-row"><span><strong>自动保存进度</strong><small>滚动停止后自动记录阅读位置</small></span><input :checked="settings.autoSave" type="checkbox" role="switch" @change="update('autoSave', ($event.target as HTMLInputElement).checked)" /></label>
        <label class="setting-row"><span><strong>窗口置顶</strong><small>桌面窗口保持在其他窗口前</small></span><input :checked="settings.alwaysOnTop" type="checkbox" role="switch" @change="update('alwaysOnTop', ($event.target as HTMLInputElement).checked)" /></label>
        <label class="setting-row"><span><strong>关闭到托盘</strong><small>关闭窗口后，仍可用老板键唤回</small></span><input :checked="settings.closeToTray" type="checkbox" role="switch" @change="update('closeToTray', ($event.target as HTMLInputElement).checked)" /></label>
      </section>
      <section class="settings-card backup-settings">
        <div class="settings-card-heading"><h2>本地备份</h2><p>备份书库、阅读进度和设置。恢复时会替换当前数据。</p></div>
        <div class="backup-actions"><button class="secondary-button" type="button" @click="emit('backup')">导出备份</button><button class="secondary-button" type="button" @click="emit('restore')">恢复备份</button></div>
      </section>
      <section class="settings-card shortcut-settings">
        <div class="settings-card-heading shortcut-settings-heading"><h2>快捷键</h2><button v-if="shortcuts.length" class="text-button" type="button" :disabled="!!saving" @click="emit('resetShortcuts')">恢复默认</button></div>
        <div v-if="drafts.length" class="shortcut-editor-list">
          <label v-for="shortcut in drafts" :key="shortcut.action" class="shortcut-editor-row"><span><strong>{{ shortcutLabels[shortcut.action] || shortcut.action }}</strong></span><input v-model="shortcut.shortcut" :aria-label="`${shortcutLabels[shortcut.action] || shortcut.action}快捷键`" :disabled="!!saving" @change="save(shortcut)" /><input v-model="shortcut.enabled" type="checkbox" :aria-label="`启用${shortcutLabels[shortcut.action] || shortcut.action}`" :disabled="!!saving" @change="save(shortcut)" /></label>
        </div>
        <div class="shortcut-list"><div v-if="!shortcuts.length"><span>老板键（桌面版）</span><kbd>Ctrl Alt Shift Z</kbd></div><div v-for="[label, keys] in keyboardHelp" :key="label"><span>{{ label }}</span><kbd>{{ keys }}</kbd></div></div>
      </section>
    </div>
  </section>
</template>
