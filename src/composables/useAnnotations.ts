import { computed, ref, type Ref } from 'vue'
import type { Book } from '../data/reader'
import { invokeCommand, isTauriRuntime } from '../data/tauri'
import type { NoteAnchor, RuntimeNote, RuntimeTag } from '../data/tauri'

const FAVORITES_KEY = 'office-reader.favorites.v1'
const TAGS_KEY = 'office-reader.tags.v1'
const NOTES_KEY = 'office-reader.notes.v1'

type AnnotationOptions = {
  books: Ref<Book[]>
  showToast: (message: string) => void
}

function readLocal<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key)
    return raw ? JSON.parse(raw) as T : fallback
  } catch {
    return fallback
  }
}

function writeLocal(key: string, value: unknown) {
  localStorage.setItem(key, JSON.stringify(value))
}

function makeId(prefix: string) {
  const randomId = typeof crypto !== 'undefined' && 'randomUUID' in crypto ? crypto.randomUUID() : `${Date.now()}-${Math.random().toString(36).slice(2)}`
  return `${prefix}-${randomId}`
}

export function useAnnotations(options: AnnotationOptions) {
  const favoriteBookIds = ref<string[]>([])
  const tagsByBook = ref<Record<string, string[]>>({})
  const notesByBook = ref<Record<string, RuntimeNote[]>>({})
  const loading = ref(false)
  const favoriteSet = computed(() => new Set(favoriteBookIds.value))

  function isFavorite(bookId: string) {
    return favoriteSet.value.has(bookId)
  }

  function tagsFor(bookId: string) {
    return tagsByBook.value[bookId] ?? []
  }

  async function load() {
    loading.value = true
    try {
      if (!isTauriRuntime()) {
        favoriteBookIds.value = readLocal<string[]>(FAVORITES_KEY, [])
        tagsByBook.value = readLocal<Record<string, string[]>>(TAGS_KEY, {})
        notesByBook.value = readLocal<Record<string, RuntimeNote[]>>(NOTES_KEY, {})
        return
      }
      favoriteBookIds.value = await invokeCommand<string[]>('list_favorite_books') ?? []
      const entries = await Promise.all(options.books.value.map(async (book) => {
        const tags = await invokeCommand<RuntimeTag[]>('get_book_tags', { bookId: book.id }) ?? []
        return [book.id, tags.map((tag) => tag.name)] as const
      }))
      tagsByBook.value = Object.fromEntries(entries)
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '加载标签和收藏失败')
    } finally {
      loading.value = false
    }
  }

  async function toggleFavorite(bookId: string) {
    try {
      const next = isTauriRuntime()
        ? await invokeCommand<boolean>('toggle_favorite', { bookId }) ?? false
        : !isFavorite(bookId)
      const nextIds = new Set(favoriteBookIds.value)
      if (next) nextIds.add(bookId)
      else nextIds.delete(bookId)
      favoriteBookIds.value = [...nextIds]
      if (!isTauriRuntime()) writeLocal(FAVORITES_KEY, favoriteBookIds.value)
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '收藏状态更新失败')
    }
  }

  async function saveTags(bookId: string, names: string[]) {
    const cleanNames = [...new Set(names.map((name) => name.trim()).filter(Boolean))]
    try {
      if (isTauriRuntime()) {
        const tags = await invokeCommand<RuntimeTag[]>('set_book_tags', { bookId, names: cleanNames }) ?? []
        tagsByBook.value = { ...tagsByBook.value, [bookId]: tags.map((tag) => tag.name) }
      } else {
        tagsByBook.value = { ...tagsByBook.value, [bookId]: cleanNames }
        writeLocal(TAGS_KEY, tagsByBook.value)
      }
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '标签保存失败')
      throw error
    }
  }

  async function loadNotes(bookId: string) {
    try {
      if (isTauriRuntime()) {
        const notes = await invokeCommand<RuntimeNote[]>('list_notes', { bookId }) ?? []
        notesByBook.value = { ...notesByBook.value, [bookId]: notes }
      } else if (!notesByBook.value[bookId]) {
        notesByBook.value = { ...notesByBook.value, [bookId]: [] }
      }
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '笔记读取失败')
    }
  }

  async function saveNote(bookId: string, chapterId: string | null, content: string, noteId?: string, anchor?: NoteAnchor) {
    const value = content.trim()
    if (!value) return
    const existing = (notesByBook.value[bookId] ?? []).find((note) => note.id === noteId)
    const timestamp = new Date().toISOString()
    const note: RuntimeNote = {
      id: noteId ?? makeId('note'),
      book_id: bookId,
      chapter_id: chapterId,
      content: value,
      paragraph_index: anchor?.paragraphIndex ?? existing?.paragraph_index ?? null,
      char_offset: anchor?.charOffset ?? existing?.char_offset ?? null,
      quote: anchor?.quote ?? existing?.quote ?? null,
      created_at: existing?.created_at ?? timestamp,
      updated_at: timestamp,
    }
    try {
      if (isTauriRuntime()) {
        await invokeCommand('save_note', { note })
      } else {
        const next = [note, ...(notesByBook.value[bookId] ?? []).filter((entry) => entry.id !== note.id)]
        notesByBook.value = { ...notesByBook.value, [bookId]: next }
        writeLocal(NOTES_KEY, notesByBook.value)
        return note
      }
      await loadNotes(bookId)
      return note
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '笔记保存失败')
      throw error
    }
  }

  async function deleteNote(bookId: string, noteId: string) {
    try {
      if (isTauriRuntime()) await invokeCommand('delete_note', { noteId })
      notesByBook.value = { ...notesByBook.value, [bookId]: (notesByBook.value[bookId] ?? []).filter((note) => note.id !== noteId) }
      if (!isTauriRuntime()) writeLocal(NOTES_KEY, notesByBook.value)
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '笔记删除失败')
      throw error
    }
  }

  function removeBook(bookId: string) {
    favoriteBookIds.value = favoriteBookIds.value.filter((id) => id !== bookId)
    const { [bookId]: _tags, ...remainingTags } = tagsByBook.value
    const { [bookId]: _notes, ...remainingNotes } = notesByBook.value
    tagsByBook.value = remainingTags
    notesByBook.value = remainingNotes
    if (!isTauriRuntime()) {
      writeLocal(FAVORITES_KEY, favoriteBookIds.value)
      writeLocal(TAGS_KEY, tagsByBook.value)
      writeLocal(NOTES_KEY, notesByBook.value)
    }
  }

  return { favoriteBookIds, tagsByBook, notesByBook, loading, isFavorite, tagsFor, load, toggleFavorite, saveTags, loadNotes, saveNote, deleteNote, removeBook }
}
