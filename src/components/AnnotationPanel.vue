<script setup lang="ts">
import { ref, watch } from 'vue'
import AppIcon from './AppIcon.vue'
import { useDialogFocus } from '../composables/useDialogFocus'
import type { Book } from '../data/reader'
import type { NoteAnchor, RuntimeNote } from '../data/tauri'

const props = defineProps<{
  book: Book
  favorite: boolean
  tags: string[]
  notes: RuntimeNote[]
  currentChapterId?: string | null
  currentChapterTitle?: string
  initialNote?: string
  initialAnchor?: NoteAnchor | null
  saveTags: (names: string[]) => Promise<void>
  saveNote: (content: string, chapterId: string | null, noteId?: string, anchor?: NoteAnchor) => Promise<void>
}>()

const emit = defineEmits<{
  close: []
  toggleFavorite: []
  locateNote: [note: RuntimeNote]
  deleteNote: [noteId: string]
  renameBook: []
}>()

const panel = ref<HTMLElement | null>(null)
useDialogFocus(panel, () => emit('close'))
const saving = ref<'tags' | 'note' | 'edit' | null>(null)
const saveError = ref('')
const tagsInput = ref('')
const noteDraft = ref('')
const anchorUsed = ref(false)
const editingNoteId = ref<string | null>(null)
const editingNoteContent = ref('')

watch(() => [props.book.id, props.tags] as const, () => {
  tagsInput.value = props.tags.join(', ')
}, { immediate: true })

watch(() => props.initialNote, (value) => {
  if (value) noteDraft.value = value
}, { immediate: true })

async function saveTags() {
  if (saving.value) return
  saving.value = 'tags'
  saveError.value = ''
  try { await props.saveTags(tagsInput.value.split(/[,，]/)) }
  catch (reason) { saveError.value = reason instanceof Error ? reason.message : '标签保存失败，请重试' }
  finally { saving.value = null }
}

async function saveDraft() {
  if (!noteDraft.value.trim() || saving.value) return
  saving.value = 'note'
  saveError.value = ''
  try {
    await props.saveNote(noteDraft.value, props.currentChapterId ?? null, undefined, anchorUsed.value ? undefined : props.initialAnchor ?? undefined)
    noteDraft.value = ''
    anchorUsed.value = true
  } catch (reason) {
    saveError.value = reason instanceof Error ? reason.message : '笔记保存失败，草稿已保留，请重试'
  } finally { saving.value = null }
}

function beginEdit(note: RuntimeNote) {
  editingNoteId.value = note.id
  editingNoteContent.value = note.content
}

async function saveEdit() {
  if (!editingNoteId.value || !editingNoteContent.value.trim() || saving.value) return
  const note = props.notes.find((entry) => entry.id === editingNoteId.value)
  saving.value = 'edit'
  saveError.value = ''
  try {
    const anchor = note && note.paragraph_index != null && note.char_offset != null && note.quote
      ? { paragraphIndex: note.paragraph_index, charOffset: note.char_offset, quote: note.quote } : undefined
    await props.saveNote(editingNoteContent.value, note?.chapter_id ?? null, editingNoteId.value, anchor)
    editingNoteId.value = null
    editingNoteContent.value = ''
  } catch (reason) {
    saveError.value = reason instanceof Error ? reason.message : '笔记保存失败，修改已保留，请重试'
  } finally { saving.value = null }
}

</script>

<template>
  <div class="annotation-backdrop" role="presentation" @click.self="emit('close')">
    <section ref="panel" class="annotation-panel" :aria-busy="!!saving" role="dialog" aria-modal="true" aria-labelledby="annotation-title">
      <header class="annotation-head">
        <div><h2 id="annotation-title">{{ book.title }}</h2><p>{{ book.author }} · {{ book.chapters.length }} 章</p></div>
        <button class="annotation-favorite" :class="{ active: favorite }" type="button" @click="emit('toggleFavorite')">{{ favorite ? '★ 已收藏' : '☆ 加入收藏' }}</button>
        <button class="text-button" type="button" @click="emit('renameBook')">重命名</button>
        <button class="source-close" type="button" aria-label="关闭" @click="emit('close')"><AppIcon name="close" size="18" /></button>
      </header>
      <p v-if="saveError" class="annotation-save-error" role="alert">{{ saveError }}</p>
      <div class="annotation-section">
        <div class="annotation-section-head"><strong>标签</strong><button class="text-button" type="button" :disabled="!!saving" @click="saveTags">保存标签</button></div>
        <input v-model="tagsInput" :disabled="!!saving" class="annotation-input" placeholder="用逗号分隔，例如：待读，悬疑" aria-label="书籍标签" @keydown.enter.prevent="saveTags" />
        <div v-if="tags.length" class="annotation-tags"><span v-for="tag in tags" :key="tag">{{ tag }}</span></div>
      </div>
      <div class="annotation-section annotation-notes">
        <div class="annotation-section-head"><strong>阅读笔记</strong><span>{{ notes.length }} 条</span></div>
        <textarea v-model="noteDraft" data-initial-focus :disabled="!!saving" class="annotation-input annotation-textarea" placeholder="记下这本书的想法或当前章节线索" aria-label="新笔记" @keydown.ctrl.enter.prevent="saveDraft"></textarea>
        <div class="annotation-note-actions"><small>{{ currentChapterTitle ? `当前章节：${currentChapterTitle}` : '笔记会保存在本机' }}</small><button class="primary-button small" type="button" :disabled="!noteDraft.trim() || !!saving" title="保存笔记 (Ctrl+Enter)" @click="saveDraft">保存笔记</button></div>
        <article v-for="note in notes" :key="note.id" class="annotation-note">
          <template v-if="editingNoteId === note.id"><textarea v-model="editingNoteContent" :disabled="!!saving" class="annotation-input annotation-textarea" aria-label="编辑笔记"></textarea><div class="annotation-note-actions"><button class="text-button" type="button" @click="editingNoteId = null">取消</button><button class="primary-button small" type="button" :disabled="!!saving || !editingNoteContent.trim()" @click="saveEdit">保存</button></div></template>
          <template v-else><p>{{ note.content }}</p><div class="annotation-note-actions"><small>{{ note.chapter_id ? '章节笔记' : '全书笔记' }}</small><span><button v-if="note.chapter_id" class="text-button" type="button" @click="emit('locateNote', note)">{{ note.char_offset != null ? '回到原文' : '打开章节' }}</button><button class="text-button" type="button" @click="beginEdit(note)">编辑</button><button class="text-button danger-text" type="button" @click="emit('deleteNote', note.id)">删除</button></span></div></template>
        </article>
        <p v-if="!notes.length" class="annotation-empty">还没有笔记。</p>
      </div>
    </section>
  </div>
</template>
