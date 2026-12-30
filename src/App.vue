<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import AppIcon from './components/AppIcon.vue'
import WindowControls from './components/WindowControls.vue'
import WindowResizeHandles from './components/WindowResizeHandles.vue'
import UpdateSettings from './components/UpdateSettings.vue'
import ChapterDirectory from './components/ChapterDirectory.vue'
import { useActionLoading } from './composables/useActionLoading'
import AnnotationPanel from './components/AnnotationPanel.vue'
import { useImporter } from './composables/useImporter'
import { useAnnotations } from './composables/useAnnotations'
import { useLibrarySearch } from './composables/useLibrarySearch'
import { useReaderSearch } from './composables/useReaderSearch'
import { useReaderLocator } from './composables/useReaderLocator'
import { createNoteAnchor } from './composables/useNoteAnchor'
import { version } from '../package.json'
import { useNoteNavigation } from './composables/useNoteNavigation'
import { Book, ReaderMode, ReaderSettings, deleteBookContent, loadBooks, loadChapterContent, loadProgress, loadSettings, makeBook, progressFor, saveBookContent, saveBooks, saveProgress, saveSettings, now, ReadingPosition } from './data/reader'
import { splitReadableLine } from './data/excelLayout'
import { invokeCommand, isTauriRuntime } from './data/tauri'
import type { NoteAnchor, RuntimeBook, RuntimeChapter, RuntimeChapterSummary } from './data/tauri'
type View = 'library' | 'reader' | 'settings' | 'about'
type VisibleExcelRow = { index: number; text: string }
type SourceSearchBook = { id: string; title: string; author: string; cover_url?: string; intro: string; words?: string }
type SourceCatalogEntry = { name: string; url: string; group: string; supported: boolean; reason: string }
type ShortcutDefinition = { action: string; shortcut: string; enabled: boolean }
type ImportEvent = { import_id: string; progress: number; message: string }
const books = ref<Book[]>(loadBooks())
const progress = ref<ReadingPosition[]>(loadProgress())
const settings = ref<ReaderSettings>(loadSettings())
const shortcuts = ref<ShortcutDefinition[]>([])
const view = ref<View>('library')
const sourceOpen = ref(false)
const sourceQuery = ref('')
const sourceResults = ref<SourceSearchBook[]>([])
const sourcePage = ref(1)
const sourceHasMore = ref(false)
const sourceLoading = ref(false)
const sourceCatalog = ref<SourceCatalogEntry[]>([])
const sourceError = ref('')
const selectedBookId = ref<string | null>(null)
const selectedChapterIndex = ref(0)
const query = ref('')
const sortBy = ref<'recent' | 'title'>('recent')
const favoriteOnly = ref(false)
const tagFilter = ref('')
const libraryView = ref<'grid' | 'list'>('grid')
const compactSidebar = ref(false)
const chapterDirectoryOpen = ref(true)
const scrollPercent = ref(0)
const { actionLoading, actionLoadingLabel, withActionLoading } = useActionLoading()
const excelSelectedRow = ref(0)
const excelSelectedColumn = ref('A')
const excelColumns = Array.from({ length: 26 }, (_, index) => String.fromCharCode(65 + index))
const excelFonts = ['宋体', '微软雅黑', '等线', '黑体', '楷体']
const excelFontSizes = [10, 11, 12, 14, 16, 18, 20, 24]
const excelContentColumnWidth = 840
const excelDisplayRows = shallowRef<string[]>([])
const excelTotalRows = shallowRef(32)
const excelLoading = shallowRef(false)
const excelLoadPercent = shallowRef(0)
const chapterLoading = ref(false)
const chapterLoadError = ref('')
const excelScrollTop = shallowRef(0)
const excelViewportHeight = shallowRef(0)
const wordScrollTop = shallowRef(0)
const wordViewportHeight = shallowRef(0)
const wordOverscan = 8
const wordLineHeight = computed(() => Math.max(25, Math.round(Number(settings.value.excelFontSize || 18) * 1.85)))
const wordParagraphHeights = computed(() => paragraphs.value.map((paragraph) => Math.max(72, Math.ceil(paragraph.length / 42) * wordLineHeight.value + 24)))
const wordParagraphPrefix = computed(() => {
  const prefix = [0]
  for (const height of wordParagraphHeights.value) prefix.push(prefix[prefix.length - 1] + height)
  return prefix
})
const wordVirtualRange = computed(() => {
  const bodyTop = Math.max(0, wordScrollTop.value - 190)
  const prefix = wordParagraphPrefix.value
  let start = 0
  while (start < paragraphs.value.length && prefix[start + 1] < bodyTop) start += 1
  let end = start
  const bodyBottom = bodyTop + Math.max(360, wordViewportHeight.value)
  while (end < paragraphs.value.length && prefix[end] < bodyBottom) end += 1
  return { start: Math.max(0, start - wordOverscan), end: Math.min(paragraphs.value.length, end + wordOverscan) }
})
const wordVisibleParagraphs = computed(() => paragraphs.value.slice(wordVirtualRange.value.start, wordVirtualRange.value.end).map((text, offset) => ({ index: wordVirtualRange.value.start + offset, text })))
const wordTopSpacer = computed(() => wordParagraphPrefix.value[wordVirtualRange.value.start] ?? 0)
const wordBottomSpacer = computed(() => (wordParagraphPrefix.value[paragraphs.value.length] ?? 0) - (wordParagraphPrefix.value[wordVirtualRange.value.end] ?? 0))
const excelReadingFontSize = computed(() => Math.max(13, Number(settings.value.excelFontSize || 12)))
const excelRowHeight = computed(() => Math.max(42, Math.round(excelReadingFontSize.value * 2.2 + 14)))
const excelHeaderHeight = 20
const excelOverscan = 8
const importInput = ref<HTMLInputElement | null>(null)
const backupInput = ref<HTMLInputElement | null>(null)
const readerSearchInput = ref<HTMLInputElement | null>(null)
const readerScroll = ref<HTMLElement | null>(null)
const toast = ref('')
const annotationBook = ref<Book | null>(null)
const annotationOpen = ref(false)
const annotationInitialNote = ref('')
const annotationInitialAnchor = ref<NoteAnchor | null>(null)
const selectedQuote = ref('')
let toastTimer: ReturnType<typeof setTimeout> | undefined
let saveTimer: ReturnType<typeof setTimeout> | undefined
let unlistenTray: (() => void) | undefined
let unlistenImport: (() => void) | undefined
let excelLoadVersion = 0
let chapterLoadVersion = 0
const selectedBook = computed(() => books.value.find((book) => book.id === selectedBookId.value) ?? null)
const currentChapter = computed(() => selectedBook.value?.chapters[selectedChapterIndex.value] ?? null)
const selectedAnchor = computed(() => currentChapter.value && selectedQuote.value ? createNoteAnchor(currentChapter.value.content, selectedQuote.value) : null)
const paragraphs = computed(() => currentChapter.value?.content.split(/\n\s*\n/).map((text) => text.trim()).filter(Boolean) ?? [])
const currentBookPercent = computed(() => {
  if (!selectedBook.value || !selectedBook.value.chapters.length) return 0
  return Math.min(100, Math.round(((selectedChapterIndex.value + scrollPercent.value / 100) / selectedBook.value.chapters.length) * 100))
})
const filteredBooks = computed(() => {
  const needle = query.value.trim().toLowerCase()
  const result = books.value.filter((book) => {
    const matchesText = !needle || (book.title + ' ' + book.author).toLowerCase().includes(needle)
    const matchesFavorite = !favoriteOnly.value || annotations.isFavorite(book.id)
    const matchesTag = !tagFilter.value || annotations.tagsFor(book.id).includes(tagFilter.value)
    return matchesText && matchesFavorite && matchesTag
  })
  return [...result].sort((a, b) => sortBy.value === 'title' ? a.title.localeCompare(b.title, 'zh-CN') : b.lastOpenedAt.localeCompare(a.lastOpenedAt))
})
const availableTags = computed(() => [...new Set(Object.values(annotations.tagsByBook.value).flat())].sort((a, b) => a.localeCompare(b, 'zh-CN')))
const totalChapters = computed(() => books.value.reduce((sum, book) => sum + book.chapters.length, 0))
const modeLabel = computed(() => settings.value.readerMode === 'word' ? 'Word 阅读' : 'Excel 阅读')
const excelFormula = computed(() => excelSelectedColumn.value === 'A' ? getExcelRowText(excelSelectedRow.value) : '')
const excelVisibleRows = computed(() => {
  const firstVisibleRow = Math.max(0, Math.floor(Math.max(0, excelScrollTop.value - excelHeaderHeight) / excelRowHeight.value))
  const start = Math.max(0, firstVisibleRow - excelOverscan)
  const viewportRows = Math.ceil(Math.max(0, excelViewportHeight.value - excelHeaderHeight) / excelRowHeight.value)
  const visibleCount = viewportRows + excelOverscan * 2 + 1
  const end = Math.min(excelTotalRows.value, start + visibleCount)
  return getVisibleExcelRows(start, end)
})
const excelGridStyle = computed(() => ({ height: String(excelTotalRows.value * excelRowHeight.value) + 'px' }))
const excelCellStyle = computed(() => ({
  fontFamily: settings.value.excelFontFamily || '宋体',
  fontSize: String(excelReadingFontSize.value) + 'px',
  lineHeight: String(Math.round(excelReadingFontSize.value * 1.65)) + 'px',
  height: String(excelRowHeight.value) + 'px',
  minHeight: String(excelRowHeight.value) + 'px',
}))

function getExcelRowText(rowIndex: number) {
  if (rowIndex === 0) return currentChapter.value?.title ?? ''
  return excelDisplayRows.value[rowIndex - 1] ?? ''
}

function getVisibleExcelRows(start: number, end: number): VisibleExcelRow[] {
  const rows: VisibleExcelRow[] = []

  for (let index = start; index < end; index += 1) {
    if (index === 0) {
      rows.push({ index, text: currentChapter.value?.title ?? '' })
      continue
    }
    rows.push({ index, text: excelDisplayRows.value[index - 1] ?? '' })
  }

  return rows
}

function syncExcelViewport() {
  if (!readerScroll.value) return
  excelScrollTop.value = readerScroll.value.scrollTop
  excelViewportHeight.value = readerScroll.value.clientHeight
}

function nextFrame() {
  return new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()))
}

async function loadExcelRows(chapter: Book['chapters'][number]) {
  const version = ++excelLoadVersion
  excelLoading.value = true
  excelLoadPercent.value = 0
  excelDisplayRows.value = []
  excelTotalRows.value = 32

  await nextTick()
  if (readerScroll.value) readerScroll.value.scrollTop = 0
  syncExcelViewport()
  await nextFrame()
  if (version !== excelLoadVersion) return

  const text = chapter.content
  const sourceLines = text.replace(/\r\n?/g, '\n').split('\n')
  const charsPerExcelRow = Math.max(30, Math.floor(excelContentColumnWidth / (excelReadingFontSize.value * 1.12)))
  const displayRows: string[] = []

  for (let lineIndex = 0; lineIndex < sourceLines.length; lineIndex += 1) {
    if (version !== excelLoadVersion) return
    const line = sourceLines[lineIndex].trim()
    if (!line) {
      displayRows.push('')
    } else {
      displayRows.push(...splitReadableLine(line, charsPerExcelRow))
    }
    if (lineIndex % 256 === 0) {
      excelLoadPercent.value = sourceLines.length ? Math.round(((lineIndex + 1) / sourceLines.length) * 100) : 100
      await nextTick()
      await nextFrame()
    }
  }

  if (version !== excelLoadVersion) return
  excelDisplayRows.value = displayRows
  excelTotalRows.value = Math.max(32, displayRows.length + 11)
  excelLoadPercent.value = 100
  excelLoading.value = false
  await nextTick()
  syncExcelViewport()
  if (readerScroll.value?.scrollTop === 0) updateScrollFromProgress()
}

function showToast(message: string) {
  toast.value = message
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = setTimeout(() => { toast.value = '' }, 2600)
}

const annotations = useAnnotations({ books, showToast })
const annotationTags = computed(() => annotationBook.value ? annotations.tagsFor(annotationBook.value.id) : [])
const annotationNotes = computed(() => annotationBook.value ? annotations.notesByBook.value[annotationBook.value.id] ?? [] : [])
const annotationFavorite = computed(() => annotationBook.value ? annotations.isFavorite(annotationBook.value.id) : false)

async function openAnnotations(book: Book, quote = '', anchor?: NoteAnchor) {
  annotationBook.value = book
  annotationOpen.value = true
  annotationInitialNote.value = quote ? '【原文摘录】\n' + quote + '\n\n' : ''
  annotationInitialAnchor.value = anchor ?? null
  await withActionLoading('加载批注', async () => {
    await annotations.load()
    await annotations.loadNotes(book.id)
  })
}

function closeAnnotations() {
  annotationOpen.value = false
  annotationBook.value = null
  annotationInitialNote.value = ''
  annotationInitialAnchor.value = null
}

function captureTextSelection() {
  const text = window.getSelection()?.toString().trim() ?? ''
  if (!text || text.length > 2000) return
  selectedQuote.value = text
}

function toggleAnnotationFavorite() {
  if (annotationBook.value) void withActionLoading('保存收藏', () => annotations.toggleFavorite(annotationBook.value!.id))
}

async function saveAnnotationTags(names: string[]) {
  const book = annotationBook.value
  if (book) await withActionLoading('保存标签', () => annotations.saveTags(book.id, names))
}

async function saveAnnotationNote(content: string, chapterId: string | null, noteId?: string, anchor?: NoteAnchor) {
  const book = annotationBook.value
  if (book) await withActionLoading('保存笔记', () => annotations.saveNote(book.id, chapterId, content, noteId, anchor))
}

async function deleteAnnotationNote(noteId: string) {
  const book = annotationBook.value
  if (book) await withActionLoading('删除笔记', () => annotations.deleteNote(book.id, noteId))
}

async function renameBook(book: Book) {
  const title = window.prompt('输入新的书名', book.title)?.trim()
  if (!title || title === book.title) return
  await withActionLoading('更新书名', async () => {
    try {
      if (isTauriRuntime() && book.contentStorage === 'tauri') {
        await invokeCommand('rename_book', { bookId: book.id, title })
      }
      book.title = title
      book.updatedAt = now()
      saveBooks(books.value)
      showToast('书名已更新')
    } catch (error) {
      showToast(error instanceof Error ? error.message : '重命名失败')
    }
  })
}

function shortcutLabel(action: string) {
  if (action === 'toggle-window') return '老板键：显示 / 隐藏窗口'
  if (action === 'toggle-compact') return '切换紧凑阅读'
  if (action === 'search-book') return '检索本书'
  if (action === 'mode-word') return '切换 Word 模式'
  if (action === 'mode-excel') return '切换 Excel 模式'
  return action
}

async function saveShortcut(shortcut: ShortcutDefinition) {
  if (!isTauriRuntime()) {
    showToast('快捷键修改需要桌面版运行时')
    return
  }
  await withActionLoading('保存快捷键', async () => {
    try {
      const updated = await invokeCommand<ShortcutDefinition>('update_shortcut', { shortcut })
      if (updated) {
        const index = shortcuts.value.findIndex((entry) => entry.action === updated.action)
        if (index >= 0) shortcuts.value.splice(index, 1, updated)
        else shortcuts.value.push(updated)
        showToast('快捷键已更新')
      }
    } catch (error) {
      showToast(error instanceof Error ? error.message : '快捷键更新失败')
    }
  })
}

async function openBook(book: Book) {
  await withActionLoading('打开书籍', async () => {
    try {
      if (book.sourceType === 'TXT' && !book.contentStorage) {
        await saveBookContent(book)
        book.contentStorage = 'indexeddb'
        book.chapters.forEach((chapter) => { chapter.content = '' })
      }
    } catch {
      showToast('无法保存这本书的正文，请检查本机存储空间')
      return
    }
    selectedBookId.value = book.id
    const latest = progress.value.filter((entry) => entry.bookId === book.id).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt))[0]
    selectedChapterIndex.value = latest ? book.chapters.findIndex((chapter) => chapter.id === latest.chapterId) : 0
    if (selectedChapterIndex.value < 0) selectedChapterIndex.value = 0
    book.lastOpenedAt = now()
    saveBooks(books.value)
    view.value = 'reader'
    await nextTick()
    if (readerScroll.value) readerScroll.value.scrollTop = 0
    syncExcelViewport()
  })
}

function goToLibrary() {
  saveCurrentProgress()
  closeReaderSearch()
  view.value = 'library'
}

async function changeMode(mode: ReaderMode) {
  if (settings.value.readerMode === mode) return
  await withActionLoading('切换阅读模式', async () => {
    let progressSaveFailed = false
    try {
      await saveCurrentProgress()
    } catch {
      progressSaveFailed = true
    }

    try {
      const confirmedMode = await invokeCommand<ReaderMode>('set_reader_mode', { mode })
      settings.value.readerMode = confirmedMode ?? mode
      const selectedMode = settings.value.readerMode === 'word' ? 'Word' : 'Excel'
      showToast(progressSaveFailed
        ? `已切换到 ${selectedMode} 阅读模式，但阅读进度保存失败`
        : `已切换到 ${selectedMode} 阅读模式`)
    } catch (error) {
      const message = error instanceof Error ? error.message : '模式切换失败，请重试'
      showToast(progressSaveFailed ? `${message}；阅读进度也未保存` : message)
    }
  })
}

function selectChapter(index: number) {
  if (!selectedBook.value) return
  saveCurrentProgress()
  selectedChapterIndex.value = Math.max(0, Math.min(index, selectedBook.value.chapters.length - 1))
  scrollPercent.value = 0
  excelSelectedRow.value = 0
  nextTick(() => {
    if (readerScroll.value) readerScroll.value.scrollTop = 0
    syncExcelViewport()
  })
}

function moveChapter(offset: number) {
  if (!selectedBook.value) return
  const next = selectedChapterIndex.value + offset
  if (next < 0 || next >= selectedBook.value.chapters.length) { showToast(offset > 0 ? '已经是最后一章' : '已经是第一章'); return }
  selectChapter(next)
}

async function saveCurrentProgress() {
  if (!selectedBook.value || !currentChapter.value) return
  const percent = currentBookPercent.value
  selectedBook.value.currentPercent = percent
  selectedBook.value.updatedAt = now()
  const next: ReadingPosition = {
    bookId: selectedBook.value.id, chapterId: currentChapter.value.id, paragraphIndex: Math.max(0, Math.round((paragraphs.value.length - 1) * scrollPercent.value / 100)), charOffset: Math.round(currentChapter.value.content.length * scrollPercent.value / 100), percent, lastReadText: currentChapter.value.content.slice(0, 60), updatedAt: now(),
  }
  const existing = progress.value.findIndex((entry) => entry.bookId === next.bookId && entry.chapterId === next.chapterId)
  if (existing >= 0) progress.value.splice(existing, 1, next); else progress.value.push(next)
  saveProgress(progress.value)
  saveBooks(books.value)
  if (isTauriRuntime() && selectedBook.value.contentStorage === 'tauri') {
    await invokeCommand('save_progress', { position: {
      book_id: next.bookId,
      chapter_id: next.chapterId,
      paragraph_index: next.paragraphIndex,
      char_offset: next.charOffset,
      percent: next.percent,
      last_read_text: next.lastReadText,
      updated_at: next.updatedAt,
    } })
  }
}

function onReaderScroll(event: Event) {
  const target = event.target as HTMLElement
  if (settings.value.readerMode === 'excel') {
    excelScrollTop.value = target.scrollTop
    excelViewportHeight.value = target.clientHeight
  }
  const max = target.scrollHeight - target.clientHeight
  wordScrollTop.value = target.scrollTop
  wordViewportHeight.value = target.clientHeight
  scrollPercent.value = max > 0 ? Math.min(100, Math.round((target.scrollTop / max) * 100)) : 0
  if (settings.value.readerMode === 'excel' && excelTotalRows.value) {
    const firstVisibleRow = Math.floor(Math.max(0, target.scrollTop - excelHeaderHeight) / excelRowHeight.value)
    excelSelectedRow.value = Math.min(excelTotalRows.value - 1, firstVisibleRow)
  }
  if (settings.value.autoSave) {
    if (saveTimer) clearTimeout(saveTimer)
    saveTimer = setTimeout(saveCurrentProgress, 500)
  }
}

function selectExcelRow(index: number) {
  excelSelectedRow.value = index
  excelSelectedColumn.value = 'A'
}

function selectExcelCell(rowIndex: number, column: string) {
  excelSelectedRow.value = rowIndex
  excelSelectedColumn.value = column
}

function adjustExcelFontSize(delta: number) {
  const current = Number(settings.value.excelFontSize || 12)
  settings.value.excelFontSize = Math.min(24, Math.max(10, current + delta))
}

async function openSourceBrowser() {
  view.value = 'library'
  sourceOpen.value = true
  sourceError.value = ''
  if (!sourceCatalog.value.length && isTauriRuntime()) {
    await withActionLoading('加载书源', async () => {
      sourceCatalog.value = await invokeCommand<SourceCatalogEntry[]>('source_catalog') ?? []
    })
  }
}

async function searchSources() {
  return searchSourcesPage(1)
}

async function searchSourcesPage(page = 1) {
  const needle = sourceQuery.value.trim()
  if (!needle) { sourceResults.value = []; sourcePage.value = 1; sourceHasMore.value = false; return }
  if (!isTauriRuntime()) { sourceError.value = '书源搜索需要桌面版运行时；浏览器预览不会发起跨域请求'; return }
  sourceLoading.value = true
  sourceError.value = ''
  try {
    await withActionLoading('搜索书源', async () => {
      const results = await invokeCommand<SourceSearchBook[]>('source_search', { query: needle, page }) ?? []
      if (!results.length && page > 1) {
        sourceHasMore.value = false
        sourceError.value = '已经是最后一页'
        return
      }
      sourceResults.value = results
      sourcePage.value = page
      sourceHasMore.value = results.length >= 10
      if (!sourceResults.value.length) sourceError.value = '没有找到匹配书籍'
    })
  } catch (error) { sourceError.value = error instanceof Error ? error.message : '搜索失败，请稍后重试' }
  finally { sourceLoading.value = false }
}

async function addSourceBook(result: SourceSearchBook) {
  if (!isTauriRuntime()) { showToast('请使用桌面版添加在线书籍'); return }
  const existing = books.value.find((book) => book.sourceId === result.id)
  if (existing) { await openBook(existing); return }
  await withActionLoading('加载在线书籍目录', async () => {
    try {
      const chapters = await invokeCommand<{ id: string; title: string; words?: string }[]>('source_chapters', { bookId: result.id }) ?? []
      if (!chapters.length) throw new Error('书源没有返回目录')
      const timestamp = now()
      const book: Book = {
        id: 'source-' + result.id, title: result.title, author: result.author, sourcePath: '在线书源 · 阅读助手', sourceType: 'Source', sourceId: result.id, sourceName: '阅读助手（优+++）', coverUrl: result.cover_url,
        totalChars: Number(result.words ?? 0), currentPercent: 0, createdAt: timestamp, updatedAt: timestamp, lastOpenedAt: timestamp,
        chapters: chapters.map((chapter, index) => ({ id: 'source-' + result.id + '-' + chapter.id, index, title: chapter.title, content: '', startOffset: 0, endOffset: Number(chapter.words ?? 0) })),
      }
      books.value.unshift(book)
      saveBooks(books.value)
      sourceOpen.value = false
      showToast('已加入《' + book.title + '》，共 ' + book.chapters.length + ' 章')
      await openBook(book)
    } catch (error) { showToast(error instanceof Error ? error.message : '加入书库失败') }
  })
}

async function downloadBook(book: Book) {
  await withActionLoading('下载书籍', async () => {
    try {
      await Promise.all(book.chapters.map((chapter) => ensureChapterContent(book, chapter)))
      const content = book.chapters.map((chapter) => chapter.title + '\n\n' + chapter.content).join('\n\n')
      const blob = new Blob([content], { type: 'text/plain;charset=utf-8' })
      const url = URL.createObjectURL(blob)
      const anchor = document.createElement('a')
      anchor.href = url
      anchor.download = book.title + '.txt'
      anchor.click()
      URL.revokeObjectURL(url)
      showToast('已下载《' + book.title + '》')
    } catch (error) { showToast(error instanceof Error ? error.message : '下载失败，请稍后重试') }
  })
}

async function shareCurrentChapter() {
  if (!selectedBook.value || !currentChapter.value) return
  const text = selectedBook.value.title + '\n' + currentChapter.value.title + '\n\n' + currentChapter.value.content
  try {
    if (navigator.share) {
      await navigator.share({ title: selectedBook.value.title, text })
      return
    }
    await navigator.clipboard.writeText(text)
    showToast('本章内容已复制到剪贴板')
  } catch (error) {
    if (error instanceof DOMException && error.name === 'AbortError') return
    showToast('分享失败，请检查系统权限')
  }
}

function deleteBook(book: Book) {
  if (!window.confirm(`确定从书库移除《${book.title}》吗？`)) return
  books.value = books.value.filter((entry) => entry.id !== book.id)
  progress.value = progress.value.filter((entry) => entry.bookId !== book.id)
  if (book.contentStorage === 'indexeddb') void deleteBookContent(book.id)
  saveBooks(books.value); saveProgress(progress.value)
  if (selectedBookId.value === book.id) { selectedBookId.value = null; view.value = 'library' }
  showToast('书籍已从书库移除')
}

function updateScrollFromProgress() {
  if (!selectedBook.value || !currentChapter.value) return
  const saved = progressFor(progress.value, selectedBook.value.id, currentChapter.value.id)
  if (saved && readerScroll.value) {
    nextTick(() => { readerScroll.value!.scrollTop = readerScroll.value!.scrollHeight * (saved.charOffset / Math.max(1, currentChapter.value!.content.length)) })
  }
}

async function setupTauriEvents() {
  if (!isTauriRuntime()) return
  const { listen } = await import('@tauri-apps/api/event')
  const unlistenTrayMode = await listen<ReaderMode>('tray-mode-requested', (event) => {
    void changeMode(event.payload)
  })
  const unlistenModeChanged = await listen<ReaderMode>('mode-changed', (event) => {
    if (event.payload === 'word' || event.payload === 'excel') settings.value.readerMode = event.payload
  })
  const unlistenGlobalShortcut = await listen<string>('global-shortcut-triggered', (event) => {
    if (event.payload === 'toggle-window') void invokeCommand<boolean>('toggle_window')
    else if (event.payload === 'mode-word') void changeMode('word')
    else if (event.payload === 'mode-excel') void changeMode('excel')
    else if (event.payload === 'toggle-compact') settings.value.compactMode = !settings.value.compactMode
    else if (event.payload === 'search-book') toggleReaderSearch()
  })
  const unlistenImportStarted = await listen<ImportEvent>('book-import-started', (event) => {
    if (event.payload.import_id !== activeImportId.value) return
    importing.value = true
    importProgress.value = event.payload.progress
    importMessage.value = event.payload.message
  })
  const unlistenImportProgress = await listen<ImportEvent>('book-import-progress', (event) => {
    if (event.payload.import_id !== activeImportId.value) return
    importProgress.value = event.payload.progress
    importMessage.value = event.payload.message
  })
  const unlistenImportEnded = await listen<ImportEvent>('book-import-finished', (event) => {
    if (event.payload.import_id !== activeImportId.value) return
    importProgress.value = 100
    importMessage.value = event.payload.message
  })
  const unlistenImportCancelled = await listen<ImportEvent>('book-import-cancelled', (event) => {
    if (event.payload.import_id !== activeImportId.value) return
    importMessage.value = event.payload.message
  })
  const unlistenImportFailed = await listen<ImportEvent>('book-import-failed', (event) => {
    if (event.payload.import_id !== activeImportId.value) return
    importMessage.value = event.payload.message
  })
  const unlistenBackupRestored = await listen('backup-restored', () => {
    void hydrateDesktopLibrary()
  })
  const unlistenExitRequested = await listen('app-exit-requested', async () => {
    await saveCurrentProgress().catch(() => undefined)
    await invokeCommand('finalize_exit')
  })
  unlistenTray = () => {
    unlistenTrayMode()
    unlistenModeChanged()
    unlistenGlobalShortcut()
    unlistenImportStarted()
    unlistenImportProgress()
    unlistenImportEnded()
    unlistenImportCancelled()
    unlistenImportFailed()
    unlistenBackupRestored()
    unlistenExitRequested()
  }
}

async function hydrateDesktopLibrary() {
  const storedMode = await invokeCommand<ReaderMode>('get_reader_mode')
  if (storedMode === 'word' || storedMode === 'excel') settings.value.readerMode = storedMode
  const storedSettings = await invokeCommand<{ reader_mode: ReaderMode; color_theme: 'light' | 'dark'; font_scale: 'small' | 'medium' | 'large'; compact_mode: boolean; always_on_top: boolean; close_to_tray: boolean; auto_save: boolean }>('get_settings')
  if (storedSettings) {
    settings.value.readerMode = storedSettings.reader_mode
    settings.value.colorTheme = storedSettings.color_theme
    settings.value.fontScale = storedSettings.font_scale
    settings.value.compactMode = storedSettings.compact_mode
    settings.value.alwaysOnTop = storedSettings.always_on_top
    settings.value.closeToTray = storedSettings.close_to_tray
    settings.value.autoSave = storedSettings.auto_save
  }
  shortcuts.value = await invokeCommand<ShortcutDefinition[]>('list_shortcuts') ?? shortcuts.value
  const runtimeBooks = await invokeCommand<RuntimeBook[]>('list_books')
  if (!runtimeBooks?.length) {
    books.value = books.value.filter((book) => book.contentStorage !== 'tauri')
    progress.value = progress.value.filter((entry) => books.value.some((book) => book.id === entry.bookId))
    saveBooks(books.value)
    saveProgress(progress.value)
    await annotations.load()
    return
  }
  const runtimeIds = new Set(runtimeBooks.map((book) => book.id))
  progress.value = progress.value.filter((entry) => !runtimeIds.has(entry.bookId))
  const hydrated = await Promise.all(runtimeBooks.map(async (runtimeBook) => {
    const runtimeChapters = await invokeCommand<RuntimeChapterSummary[]>('get_chapters', { bookId: runtimeBook.id }) ?? []
    const runtimeProgress = await invokeCommand<{
      book_id: string; chapter_id: string; paragraph_index: number; char_offset: number;
      percent: number; last_read_text?: string | null; updated_at: string
    } | null>('get_progress', { bookId: runtimeBook.id })
    if (runtimeProgress) {
      const progressEntry: ReadingPosition = {
        bookId: runtimeProgress.book_id,
        chapterId: runtimeProgress.chapter_id,
        paragraphIndex: runtimeProgress.paragraph_index,
        charOffset: runtimeProgress.char_offset,
        percent: runtimeProgress.percent,
        lastReadText: runtimeProgress.last_read_text ?? '',
        updatedAt: runtimeProgress.updated_at,
      }
      const localIndex = progress.value.findIndex((entry) => entry.bookId === runtimeBook.id)
      if (localIndex >= 0) progress.value.splice(localIndex, 1, progressEntry)
      else progress.value.push(progressEntry)
    }
    return {
      id: runtimeBook.id,
      title: runtimeBook.title,
      author: runtimeBook.author ?? '未知作者',
      sourcePath: runtimeBook.source_path,
      sourceType: runtimeBook.source_type === 'markdown'
        ? 'Markdown' as const
        : runtimeBook.source_type === 'html'
          ? 'HTML' as const
          : runtimeBook.source_type === 'epub'
            ? 'EPUB' as const
            : runtimeBook.source_type === 'docx'
              ? 'DOCX' as const
              : runtimeBook.source_type === 'xlsx'
                ? 'XLSX' as const
                : 'TXT' as const,
      totalChars: runtimeBook.total_chars,
      currentPercent: Math.round(runtimeBook.current_percent),
      createdAt: runtimeBook.created_at,
      updatedAt: runtimeBook.updated_at,
      lastOpenedAt: runtimeBook.last_opened_at ?? runtimeBook.updated_at,
      contentStorage: 'tauri' as const,
      chapters: runtimeChapters.map((chapter) => ({
        id: chapter.id,
        index: chapter.chapter_index,
        title: chapter.title,
        content: '',
        startOffset: chapter.start_offset,
        endOffset: chapter.end_offset,
      })),
    }
  }))
  books.value = hydrated
  saveBooks(books.value)
  saveProgress(progress.value)
  await annotations.load()
}

const { importing, importProgress, importMessage, activeImportId, encodingDialogOpen, importEncoding, triggerImport, cancelImport, createBackup, restoreShortcutDefaults, triggerRestore, exportOffice, onBackupFileChange, onFileChange, confirmImportEncoding, cancelImportEncoding } = useImporter({
  books, progress, settings, shortcuts, importInput, backupInput, openBook, hydrateDesktopLibrary, withActionLoading, afterRestore: async () => { await annotations.load() }, showToast,
})

const { results: librarySearchResults, loading: librarySearchLoading, active: librarySearchActive, openResult: openLibrarySearchResult } = useLibrarySearch({
  query,
  books,
  openBook,
  showToast,
  readerScroll,
  syncExcelViewport,
  selectedChapterIndex,
  ensureChapterContent,
})

async function ensureChapterContent(book: Book, chapter: Book['chapters'][number]) {
  if (chapter.content) return
  if (book.contentStorage === 'tauri') {
    const loaded = await invokeCommand<RuntimeChapter>('get_chapter_content', { bookId: book.id, chapterId: chapter.id })
    if (!loaded) throw new Error('章节读取失败，请重试')
    chapter.content = loaded.content
    return
  }
  if (book.sourceType === 'Source') {
    if (!book.sourceId) throw new Error('在线书籍缺少书源 ID')
    if (book.contentStorage === 'indexeddb') {
      const cached = await loadChapterContent(book.id, chapter.id)
      if (cached) {
        chapter.content = cached
        return
      }
    }
    const sourceChapterId = chapter.id.split('-').pop() ?? ''
    const content = await invokeCommand<string>('source_chapter_content', { bookId: book.sourceId, chapterId: sourceChapterId })
    if (!content) throw new Error('在线章节读取失败，请重试')
    chapter.content = content.replace(/\r\n?/g, '\n').trim()
    await saveBookContent(book)
    book.contentStorage = 'indexeddb'
    saveBooks(books.value)
    return
  }
  if (book.contentStorage === 'indexeddb') {
    const content = await loadChapterContent(book.id, chapter.id)
    if (content === undefined) throw new Error('本地章节内容不存在，请重新导入 TXT')
    chapter.content = content
  }
}

const { locate: locateReaderSearchResult } = useReaderLocator({
  readerScroll, selectedBook, currentChapter, readerMode: computed(() => settings.value.readerMode),
  wordParagraphHeights, wordParagraphPrefix, excelLoading, excelDisplayRows, excelRowHeight, excelHeaderHeight, nextFrame,
})

const { locateNote } = useNoteNavigation({ selectedBook, selectChapter, ensureChapterContent, locate: locateReaderSearchResult, close: closeAnnotations, showToast })

const { query: readerSearchQuery, results: readerSearchResults, open: readerSearchOpen, loading: readerSearchLoading, error: readerSearchError, toggle: toggleReaderSearch, close: closeReaderSearch, search: searchCurrentBook, jump: jumpToSearchResult } = useReaderSearch({
  selectedBook,
  readerScroll,
  readerSearchInput,
  ensureChapterContent,
  selectChapter,
  locateResult: locateReaderSearchResult,
})

async function prepareChapter(chapter: Book['chapters'][number], mode: ReaderMode, version: number) {
  const book = selectedBook.value
  if (!book) return
  chapterLoading.value = true
  chapterLoadError.value = ''
  await withActionLoading(mode === 'excel' ? '加载工作表' : '加载章节', async () => {
    try {
      await ensureChapterContent(book, chapter)
      if (version !== chapterLoadVersion) return
      chapterLoading.value = false
      if (mode === 'excel') await loadExcelRows(chapter)
      else updateScrollFromProgress()
    } catch (error) {
      if (version !== chapterLoadVersion) return
      chapterLoadError.value = error instanceof Error ? error.message : '章节读取失败，请重试'
      showToast(chapterLoadError.value)
    } finally {
      if (version === chapterLoadVersion) chapterLoading.value = false
    }
  })
}

function retryCurrentChapter() {
  const chapter = currentChapter.value
  if (chapter) void prepareChapter(chapter, settings.value.readerMode, ++chapterLoadVersion)
}

function handleShortcut(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  const isTyping = target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA' || target?.isContentEditable
  if (event.key === 'Escape' && readerSearchOpen.value) { event.preventDefault(); closeReaderSearch(); return }
  if (event.ctrlKey && event.key.toLowerCase() === 'f' && view.value === 'reader') { event.preventDefault(); toggleReaderSearch(); return }
  if (!isTyping && view.value === 'reader' && event.altKey && !event.ctrlKey && !event.shiftKey && event.code === 'ArrowLeft') { event.preventDefault(); moveChapter(-1); return }
  if (!isTyping && view.value === 'reader' && event.altKey && !event.ctrlKey && !event.shiftKey && event.code === 'ArrowRight') { event.preventDefault(); moveChapter(1); return }
  if (event.ctrlKey && event.altKey && event.code === 'Digit1') { event.preventDefault(); changeMode('word') }
  if (event.ctrlKey && event.altKey && event.code === 'Digit2') { event.preventDefault(); changeMode('excel') }
  if (event.ctrlKey && event.altKey && event.code === 'Space') { event.preventDefault(); view.value = view.value === 'reader' ? 'library' : 'reader' }
  if (event.key === 'Escape' && settings.value.compactMode) settings.value.compactMode = false
}

watch(settings, (next) => {
  saveSettings(next)
  if (isTauriRuntime()) {
    void invokeCommand('update_settings', { settings: {
      reader_mode: next.readerMode, color_theme: next.colorTheme, font_scale: next.fontScale,
      compact_mode: next.compactMode, always_on_top: next.alwaysOnTop, close_to_tray: next.closeToTray,
      auto_save: next.autoSave,
    } })
  }
}, { deep: true })
watch([currentChapter, () => settings.value.readerMode], ([chapter, mode]) => {
  const version = ++chapterLoadVersion
  scrollPercent.value = 0
  excelSelectedRow.value = 0
  if (chapter && mode === 'excel') {
    void prepareChapter(chapter, mode, version)
    return
  }
  excelLoadVersion += 1
  excelLoading.value = false
  if (chapter) void prepareChapter(chapter, mode, version)
  else chapterLoading.value = false
})
onMounted(() => {
  window.addEventListener('keydown', handleShortcut)
  void hydrateDesktopLibrary()
  void setupTauriEvents()
})
onBeforeUnmount(() => { excelLoadVersion += 1; window.removeEventListener('keydown', handleShortcut); unlistenTray?.(); saveCurrentProgress(); if (toastTimer) clearTimeout(toastTimer); if (saveTimer) clearTimeout(saveTimer) })
</script>
<template>
  <div class="app-shell" :class="[settings.colorTheme, settings.readerMode, { 'is-compact': settings.compactMode, 'reader-view': view === 'reader', 'word-reader': view === 'reader' && settings.readerMode === 'word', 'excel-reader-view': view === 'reader' && settings.readerMode === 'excel' }]">
    <WindowResizeHandles />
    <input ref="backupInput" type="file" accept=".json,application/json" hidden @change="onBackupFileChange" />
    <aside class="side-rail" :class="{ collapsed: compactSidebar }">
      <div class="brand"><div class="brand-mark">OR</div><div v-if="!compactSidebar"><strong>Office Reader</strong><span>办公式小说阅读器</span></div></div>
      <nav class="main-nav" aria-label="主导航">
        <p v-if="!compactSidebar" class="nav-group-label">阅读空间</p>
        <button :class="{ active: view === 'reader' }" :disabled="!selectedBook" @click="view = 'reader'"><AppIcon name="book" /><span v-if="!compactSidebar">正在阅读</span></button>
        <p v-if="!compactSidebar" class="nav-group-label nav-group-label-spaced">书籍管理</p>
        <button :class="{ active: view === 'library' && !sourceOpen }" @click="sourceOpen = false; view = 'library'"><AppIcon name="library" /><span v-if="!compactSidebar">我的书库</span><em v-if="!compactSidebar">{{ books.length }}</em></button>
        <button :class="{ active: sourceOpen }" @click="openSourceBrowser"><AppIcon name="search" /><span v-if="!compactSidebar">在线书源</span></button>
        <p v-if="!compactSidebar" class="nav-group-label nav-group-label-spaced">偏好设置</p>
        <button :class="{ active: view === 'settings' }" @click="sourceOpen = false; view = 'settings'"><AppIcon name="settings" /><span v-if="!compactSidebar">阅读设置</span></button>
      </nav>
      <div class="rail-footer">
        <p v-if="!compactSidebar" class="nav-group-label rail-system-label">软件</p>
        <button class="rail-version" :class="{ active: view === 'about' }" :aria-label="`软件更新，当前版本 ${version}`" @click="sourceOpen = false; view = 'about'">
          <AppIcon name="download" />
          <span v-if="!compactSidebar" class="rail-version-copy"><strong>软件更新</strong><small>当前版本 v{{ version }}</small></span>
        </button>
        <div v-if="!compactSidebar" class="shortcut-hint"><span>老板键</span><kbd>Ctrl</kbd><kbd>Alt</kbd><kbd>Shift</kbd><kbd>Z</kbd></div>
        <button class="rail-toggle" :aria-label="compactSidebar ? '展开侧栏' : '收起侧栏'" @click="compactSidebar = !compactSidebar"><AppIcon :name="compactSidebar ? 'chevron' : 'back'" /></button>
      </div>
    </aside>

    <main class="main-shell">
      <div v-if="actionLoading" class="action-loading-indicator" role="status" aria-live="polite">
        <span class="action-loading-spinner" aria-hidden="true"></span>{{ actionLoadingLabel }}
      </div>
      <div v-if="importing" class="import-progress-dialog" role="status" aria-live="polite">
        <div class="import-progress-head"><strong>正在导入文档</strong><span>{{ importProgress }}%</span></div>
        <div class="import-progress-track"><span :style="{ width: importProgress + '%' }"></span></div>
        <p>{{ importMessage }}</p>
        <button type="button" @click="cancelImport">取消导入</button>
      </div>
      <div v-if="encodingDialogOpen" class="encoding-dialog-backdrop" role="presentation">
        <section class="encoding-dialog" role="dialog" aria-modal="true" aria-labelledby="encoding-dialog-title">
          <h2 id="encoding-dialog-title">选择文档编码</h2>
          <p>文件不是 UTF-8，请选择原文件编码后重试。</p>
          <select v-model="importEncoding" aria-label="文件编码">
            <option value="gb18030">简体中文（GB18030）</option>
            <option value="big5">繁体中文（Big5）</option>
            <option value="utf-16le">Unicode（UTF-16 LE）</option>
            <option value="utf-16be">Unicode（UTF-16 BE）</option>
            <option value="utf-8">UTF-8</option>
          </select>
          <div class="encoding-dialog-actions">
            <button type="button" class="secondary-button" @click="cancelImportEncoding">取消</button>
            <button type="button" class="primary-button" @click="confirmImportEncoding">重新导入</button>
          </div>
        </section>
      </div>
      <header class="top-bar" data-tauri-drag-region="deep">
        <div class="breadcrumbs"><span>Office Reader</span><AppIcon name="chevron" size="14" /><strong>{{ view === 'library' ? '我的书库' : view === 'reader' ? selectedBook?.title : view === 'about' ? '软件更新' : '阅读设置' }}</strong></div>
        <div class="top-actions" @mousedown.stop>
          <button class="icon-button" :title="settings.colorTheme === 'light' ? '切换深色' : '切换浅色'" @click="settings.colorTheme = settings.colorTheme === 'light' ? 'dark' : 'light'"><AppIcon :name="settings.colorTheme === 'light' ? 'moon' : 'sun'" /></button>
          <button v-if="view === 'reader'" class="mode-pill" @click="changeMode(settings.readerMode === 'word' ? 'excel' : 'word')"><span class="mode-dot" :class="settings.readerMode"></span>{{ modeLabel }}<AppIcon name="chevron" size="14" /></button>
          <div class="avatar">阅</div>
          <WindowControls />
        </div>
      </header>

      <section v-if="view === 'library'" class="page library-page">
        <div class="page-heading"><div><p class="eyebrow">LOCAL LIBRARY</p><h1>把故事放在<br /><span>熟悉的桌面上。</span></h1><p class="heading-copy">从 TXT、Markdown、HTML、EPUB 或 DOCX/XLSX 开始，也可以接入在线书源搜索、阅读和下载。</p></div><div class="heading-actions"><button class="secondary-button" @click="openSourceBrowser"><AppIcon name="search" size="16" />书源搜索</button><button class="primary-button" @click="triggerImport"><AppIcon name="plus" size="17" />导入文档</button></div></div>
        <input ref="importInput" type="file" accept=".txt,.md,.markdown,.html,.htm,.epub,.docx,.xlsx,text/plain,text/markdown,text/html,application/epub+zip,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" hidden @change="onFileChange" />
        <div class="summary-strip"><div><span class="summary-number">{{ books.length }}</span><span>本书</span></div><div><span class="summary-number">{{ totalChapters }}</span><span>个章节</span></div><div><span class="summary-number">{{ books.filter((book) => book.currentPercent > 0).length }}</span><span>本读过</span></div><div class="summary-note"><span class="live-dot"></span>数据保存在本机</div></div>
        <div class="library-toolbar"><div class="search-field"><AppIcon name="search" size="17" /><input v-model="query" placeholder="搜索书名、作者或正文" aria-label="搜索书名、作者或正文" /></div><div class="toolbar-right"><button class="favorite-filter" :class="{ active: favoriteOnly }" type="button" @click="favoriteOnly = !favoriteOnly">{{ favoriteOnly ? "★ 只看收藏" : "☆ 只看收藏" }}</button><select v-if="availableTags.length" v-model="tagFilter" aria-label="按标签筛选"><option value="">全部标签</option><option v-for="tag in availableTags" :key="tag" :value="tag">{{ tag }}</option></select><select v-model="sortBy" aria-label="排序"><option value="recent">最近阅读</option><option value="title">按书名</option></select><button class="view-toggle" :class="{ active: libraryView === 'grid' }" aria-label="网格视图" @click="libraryView = 'grid'"><AppIcon name="grid" size="16" /></button><button class="view-toggle" :class="{ active: libraryView === 'list' }" aria-label="列表视图" @click="libraryView = 'list'"><AppIcon name="list" size="16" /></button></div></div>
        <div v-if="librarySearchActive" class="library-search-meta"><span v-if="librarySearchLoading" class="action-loading-spinner" aria-hidden="true"></span>{{ librarySearchLoading ? '正在检索书名、章节和正文…' : '全文搜索：' + librarySearchResults.length + ' 条结果' }}</div>
        <div v-if="librarySearchActive && librarySearchResults.length" class="reader-search-results library-search-results"><button v-for="result in librarySearchResults" :key="result.chapter_id" type="button" class="reader-search-result" @click="openLibrarySearchResult(result)"><span>{{ result.book_title }} · {{ result.chapter_title }}</span><strong>{{ result.excerpt }}</strong></button></div>
        <div v-if="filteredBooks.length" class="book-grid" :class="{ 'book-list': libraryView === 'list' }"><article v-for="book in filteredBooks" :key="book.id" class="book-card" @click="openBook(book)"><div class="book-cover" :class="book.id.includes('window') ? 'cover-night' : 'cover-ink'"><span class="cover-kicker">{{ book.sourceType === 'Demo' ? 'OFFICE READER / SAMPLE' : 'PLAIN TEXT EDITION' }}</span><strong>{{ book.title }}</strong><small>{{ book.author }}</small><i>{{ String(book.title).slice(0, 1) }}</i></div><div class="book-meta"><div><h3>{{ book.title }}</h3><p>{{ book.author }} · {{ book.chapters.length }} 章</p><div v-if="annotations.tagsFor(book.id).length" class="book-tags"><span v-for="tag in annotations.tagsFor(book.id)" :key="tag">{{ tag }}</span></div></div><button class="favorite-button" :class="{ active: annotations.isFavorite(book.id) }" :aria-label="annotations.isFavorite(book.id) ? '取消收藏' : '加入收藏'" :title="annotations.isFavorite(book.id) ? '取消收藏' : '加入收藏'" @click.stop="void withActionLoading('保存收藏', () => annotations.toggleFavorite(book.id))">{{ annotations.isFavorite(book.id) ? '★' : '☆' }}</button><button v-if="book.contentStorage === 'tauri'" class="office-export-button" aria-label="导出 DOCX" title="导出 DOCX" @click.stop="void exportOffice(book, 'docx')">W</button><button v-if="book.contentStorage === 'tauri'" class="office-export-button" aria-label="导出 XLSX" title="导出 XLSX" @click.stop="void exportOffice(book, 'xlsx')">X</button><button v-if="book.sourceType === 'Source'" class="more-button" aria-label="下载书籍" title="下载 TXT" @click.stop="downloadBook(book)">↓</button><button class="more-button" aria-label="收藏、标签和笔记" title="收藏、标签和笔记" @click.stop="openAnnotations(book)">⋯</button><button class="more-button" aria-label="删除书籍" title="删除书籍" @click.stop="deleteBook(book)"><AppIcon name="more" /></button></div><div class="book-progress"><div><span>阅读进度</span><b>{{ book.currentPercent }}%</b></div><div class="progress-track"><span :style="{ width: `${book.currentPercent}%` }"></span></div></div></article></div>
        <div v-else-if="!librarySearchResults.length" class="empty-state"><div class="empty-mark"><AppIcon name="book" size="28" /></div><h2>{{ query ? '没有找到匹配书籍' : '书库里还没有这本书' }}</h2><p>{{ query ? '尝试搜索其他书名、作者或正文关键词。' : '导入 TXT、Markdown、HTML 或 EPUB 文件，Office Reader 会自动识别章节。' }}</p><button class="primary-button" @click="triggerImport"><AppIcon name="upload" size="17" />选择文件</button></div>
      </section>

      <div v-if="sourceOpen" class="source-overlay" role="dialog" aria-modal="true" aria-label="书源搜索">
        <section class="source-panel">
          <header class="source-panel-head"><div><p class="eyebrow">NOVEL SOURCES</p><h2>书源搜索</h2><p>当前已接入阅读助手书源；两份远程书源清单会自动检查适配状态。</p></div><button class="source-close" aria-label="关闭" @click="sourceOpen = false">×</button></header>
          <div class="source-search-bar"><AppIcon name="search" size="18" /><input v-model="sourceQuery" placeholder="搜索书名或作者，例如：斗破苍穹" @keydown.enter="searchSources" /><button class="primary-button" :disabled="sourceLoading" @click="searchSources">{{ sourceLoading ? '搜索中…' : '搜索' }}</button></div>
          <div v-if="sourceError" class="source-error">{{ sourceError }}</div>
          <div v-if="sourceResults.length" class="source-results"><article v-for="result in sourceResults" :key="result.id" class="source-result"><div class="source-cover" :style="result.cover_url ? { backgroundImage: 'url(' + result.cover_url + ')' } : undefined"></div><div class="source-result-body"><div class="source-result-title"><div><h3>{{ result.title }}</h3><p>{{ result.author }}<span v-if="result.words"> · {{ result.words }} 字</span></p></div><button class="primary-button small" @click="addSourceBook(result)">加入书库</button></div><p>{{ result.intro || '暂无简介' }}</p></div></article></div><div v-if="sourceResults.length" class="source-pagination"><button type="button" :disabled="sourcePage === 1 || sourceLoading" @click="searchSourcesPage(sourcePage - 1)">上一页</button><span>第 {{ sourcePage }} 页</span><button type="button" :disabled="!sourceHasMore || sourceLoading" @click="searchSourcesPage(sourcePage + 1)">下一页</button></div>
          <div v-else class="source-empty"><AppIcon name="search" size="26" /><strong>输入关键词开始搜索</strong><span>加入书库后，章节会按需读取，也可以导出为 TXT。</span></div>
          <div class="source-catalog"><div class="source-catalog-head"><strong>书源状态</strong><span>{{ sourceCatalog.length ? sourceCatalog.length + ' 条' : '桌面版打开后加载' }}</span></div><div v-if="sourceCatalog.length" class="source-catalog-list"><div v-for="source in sourceCatalog.slice(0, 12)" :key="source.name + source.url" class="source-catalog-row"><span class="source-status" :class="{ supported: source.supported }"></span><strong>{{ source.name }}</strong><span>{{ source.supported ? source.reason : '脚本型书源，待适配' }}</span></div></div></div>
        </section>
      </div>

      <section v-if="view === 'reader' && selectedBook" class="reader-page">
        <div class="reader-toolbar"><button class="back-button" @click="goToLibrary"><AppIcon name="back" size="16" />书库</button><div class="reader-title"><strong>{{ selectedBook.title }}</strong><span>{{ currentChapter?.title }}</span></div><div class="reader-actions"><button class="mode-switch" :class="{ active: settings.readerMode === 'word' }" @click="changeMode('word')">Word</button><button class="mode-switch" :class="{ active: settings.readerMode === 'excel' }" @click="changeMode('excel')">Excel</button><span class="toolbar-divider"></span><button v-if="selectedQuote" class="icon-button selected-note-button" title="为选中文本添加笔记" @click="openAnnotations(selectedBook, selectedQuote, selectedAnchor ?? undefined)">✎</button><button class="icon-button" :class="{ active: annotationFavorite }" title="收藏、标签和笔记" @click="openAnnotations(selectedBook)">{{ annotationFavorite ? '★' : '☆' }}</button><button v-if="selectedBook.sourceType === 'Source'" class="icon-button" title="下载 TXT" @click="downloadBook(selectedBook)">↓</button><button class="icon-button" title="上一章（Alt + ←）" @click="moveChapter(-1)"><AppIcon name="arrow-left" size="16" /></button><button class="icon-button" title="下一章（Alt + →）" @click="moveChapter(1)"><AppIcon name="arrow-right" size="16" /></button></div></div>
        <div v-if="readerSearchOpen" class="reader-search-panel" role="dialog" aria-label="检索本书">
          <div class="reader-search-head"><strong>检索本书</strong><button type="button" aria-label="关闭检索" @click="closeReaderSearch">×</button></div>
          <div class="reader-search-input"><AppIcon name="search" size="16" /><input ref="readerSearchInput" v-model="readerSearchQuery" placeholder="输入关键词" aria-label="检索关键词" @keydown.enter="searchCurrentBook" @keydown.escape="closeReaderSearch" /><button type="button" @click="searchCurrentBook">检索</button></div>
          <div class="reader-search-meta"><span v-if="readerSearchLoading" class="action-loading-spinner" aria-hidden="true"></span>{{ readerSearchLoading ? '正在检索章节…' : readerSearchQuery ? `${readerSearchResults.length}${readerSearchResults.length >= 80 ? '+' : ''} 条结果` : '支持检索书名、章节和正文' }}</div>
          <div v-if="readerSearchError" class="reader-search-empty">{{ readerSearchError }}</div>
          <div v-else class="reader-search-results"><button v-for="(result, index) in readerSearchResults" :key="`${result.chapterIndex}-${result.matchOffset}-${index}`" type="button" class="reader-search-result" @click="jumpToSearchResult(result)"><span>{{ result.chapterTitle }}</span><strong>{{ result.excerpt }}</strong></button></div>
        </div>
        <div class="reader-layout" :class="{ 'chapter-directory-closed': settings.readerMode === 'excel' && !chapterDirectoryOpen }">
        <ChapterDirectory :key="selectedBook.id" :book="selectedBook" :selected-index="selectedChapterIndex" :percent="currentBookPercent" @select="selectChapter" />
        <div v-if="settings.readerMode === 'excel'" class="excel-shell">
          <div class="excel-app-strip" data-tauri-drag-region="deep">
            <div class="excel-wps-brand"><span class="excel-wps-mark">W</span><strong>WPS Office</strong></div>
            <div class="excel-document-tabs">
              <button class="excel-document-tab active" disabled title="阅读模式只读"><span class="excel-document-icon excel-document-icon-sheet">S</span><span>{{ selectedBook.title }}.et</span><AppIcon name="close" size="12" /></button>
              <button class="excel-document-tab" disabled title="阅读模式只读"><span class="excel-document-icon excel-document-icon-word">W</span><span>WPS文字文档.wps</span><AppIcon name="close" size="12" /></button>
              <button class="excel-new-tab" aria-label="新建文档" disabled title="阅读模式只读">＋</button>
            </div>
            <div class="excel-window-actions"><button disabled title="阅读模式只读">⌁</button><button disabled title="阅读模式只读">登录</button><WindowControls /></div>
          </div>
          <div class="excel-command-row">
            <div class="excel-command-leading"><button class="excel-menu-button" title="返回书库" @click="goToLibrary"><AppIcon name="back" size="14" /></button><button class="excel-directory-toggle" :class="{ active: chapterDirectoryOpen }" :aria-expanded="chapterDirectoryOpen" aria-controls="chapter-directory" :title="chapterDirectoryOpen ? '隐藏章节目录' : '显示章节目录'" @click="chapterDirectoryOpen = !chapterDirectoryOpen"><AppIcon name="library" size="14" /><span>目录</span></button><button class="excel-command-file" disabled title="阅读模式只读">文件</button><button class="excel-command-icon" disabled title="阅读模式只读">▣</button><button class="excel-command-icon" disabled title="阅读模式只读">↶</button><button class="excel-command-icon" disabled title="阅读模式只读">↷</button></div>
            <nav class="excel-nav-tabs" aria-label="工作表功能区"><button class="active" disabled title="阅读模式只读">开始</button><button disabled title="阅读模式只读">插入</button><button disabled title="阅读模式只读">页面布局</button><button disabled title="阅读模式只读">公式</button><button disabled title="阅读模式只读">数据</button><button disabled title="阅读模式只读">审阅</button><button disabled title="阅读模式只读">视图</button><button disabled title="阅读模式只读">工具</button><button disabled title="阅读模式只读">会员专享</button></nav>
            <div class="excel-command-trailing"><button title="检索本书" aria-label="检索本书" @click="toggleReaderSearch">⌕</button><button class="excel-mode-button" @click="changeMode('word')">Word</button><button class="excel-mode-button active" @click="changeMode('excel')">Excel</button></div>
          </div>
          <div class="excel-ribbon">
            <div class="excel-ribbon-group excel-ribbon-clipboard"><button class="excel-ribbon-button excel-ribbon-paste" disabled title="阅读模式只读"><b>粘贴</b><small>剪贴板</small></button><button class="excel-ribbon-icon" disabled title="阅读模式只读">剪切</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">复制</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">格式刷</button></div>
            <div class="excel-ribbon-group excel-ribbon-font"><select v-model="settings.excelFontFamily" class="excel-ribbon-select excel-ribbon-font-select" aria-label="字体" title="字体"><option v-for="font in excelFonts" :key="font" :value="font">{{ font }}</option></select><select v-model.number="settings.excelFontSize" class="excel-ribbon-select excel-ribbon-size" aria-label="字号" title="字号"><option v-for="size in excelFontSizes" :key="size" :value="size">{{ size }}</option></select><button class="excel-ribbon-icon excel-ribbon-symbol" title="增大字号" aria-label="增大字号" @click="adjustExcelFontSize(1)">A<sup>+</sup></button><button class="excel-ribbon-icon excel-ribbon-symbol" title="减小字号" aria-label="减小字号" @click="adjustExcelFontSize(-1)">A<sup>−</sup></button><button class="excel-ribbon-icon excel-ribbon-bold" disabled title="阅读模式只读">B</button><button class="excel-ribbon-icon excel-ribbon-italic" disabled title="阅读模式只读">I</button><button class="excel-ribbon-icon excel-ribbon-underline" disabled title="阅读模式只读">U</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">边框</button><button class="excel-ribbon-icon excel-ribbon-color" disabled title="阅读模式只读">A</button></div>
            <div class="excel-ribbon-group excel-ribbon-align"><button class="excel-ribbon-icon" disabled title="阅读模式只读">☰</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">≡</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">☷</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">↔</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">换行</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">合并</button></div>
            <div class="excel-ribbon-group excel-ribbon-number"><div class="excel-ribbon-select excel-ribbon-number-select">常规⌄</div><button class="excel-ribbon-icon" disabled title="阅读模式只读">货币</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">%</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">千分位</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">←0</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">0→</button></div>
            <div class="excel-ribbon-group excel-ribbon-editing"><button class="excel-ribbon-icon" disabled title="阅读模式只读">行和列⌄</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">填充⌄</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">排序⌄</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">筛选</button><button class="excel-ribbon-icon" disabled title="阅读模式只读">查找</button></div>
          </div>
          <div class="excel-formula-bar"><button class="excel-name-box" disabled title="阅读模式只读">{{ excelSelectedColumn }}{{ excelSelectedRow + 1 }}<span>⌄</span></button><button class="excel-fx" disabled title="阅读模式只读">fx</button><div class="excel-formula-input">{{ excelFormula }}</div><div v-if="chapterLoading || excelLoading" class="excel-loading" role="status" aria-live="polite"><span class="excel-spinner" aria-hidden="true"></span><span>{{ chapterLoading ? '正在读取章节' : `加载中 ${excelLoadPercent}%` }}</span></div></div>
          <div ref="readerScroll" class="excel-workspace" @scroll="onReaderScroll" @mouseup="captureTextSelection">
            <div v-if="chapterLoadError" class="chapter-load-notice" role="alert"><span>{{ chapterLoadError }}</span><button type="button" @click="retryCurrentChapter">重试</button></div>
            <div class="excel-sheet">
              <div class="excel-column-header"><span class="corner-cell"></span><button v-for="column in excelColumns" :key="column" type="button" :class="{ selected: column === excelSelectedColumn }" @click="excelSelectedColumn = column">{{ column }}</button></div>
              <div class="excel-grid" role="grid" aria-label="Excel 阅读工作表" :style="excelGridStyle">
                <div v-for="row in excelVisibleRows" :key="row.index" class="excel-row" role="row" :aria-rowindex="row.index + 1" :style="{ top: `${row.index * excelRowHeight}px`, height: `${excelRowHeight}px` }">
                  <button type="button" class="excel-row-number" :class="{ selected: row.index === excelSelectedRow }" :style="{ height: String(excelRowHeight) + 'px', minHeight: String(excelRowHeight) + 'px' }" :aria-label="'第 ' + (row.index + 1) + ' 行'" @click="selectExcelRow(row.index)">{{ row.index + 1 }}</button>
                  <button v-for="column in excelColumns" :key="column" type="button" class="excel-cell" :class="{ selected: row.index === excelSelectedRow && column === excelSelectedColumn, 'has-text': column === 'A' && Boolean(row.text), 'excel-title-cell': row.index === 0 && column === 'A' }" :style="excelCellStyle" :aria-label="column + (row.index + 1)" @click="selectExcelCell(row.index, column)">
                    <span v-if="column === 'A' && row.text" class="excel-cell-text">{{ row.text }}</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
          <div class="excel-chapter-bar"><button :disabled="selectedChapterIndex === 0" @click="moveChapter(-1)">‹ 上一章</button><strong>{{ currentChapter?.title }}</strong><span>第 {{ selectedChapterIndex + 1 }} / {{ selectedBook.chapters.length }} 章 · {{ currentBookPercent }}%</span><button :disabled="selectedChapterIndex === selectedBook.chapters.length - 1" @click="moveChapter(1)">下一章 ›</button></div>
          <div class="excel-status-bar"><span>就绪</span><span>工作表视图</span><span class="excel-status-spacer"></span><span>缩放 100%</span></div>
        </div>
        <div v-else class="word-shell">
        <div class="word-titlebar" data-tauri-drag-region="deep">
          <button class="word-back" @click="goToLibrary">‹ 书库</button>
          <div class="word-document-title"><strong>{{ selectedBook.title }}</strong><span>{{ currentChapter?.title }}</span></div>
          <span class="word-save-state"><span class="word-save-dot"></span>本地保存</span>
          <span class="word-menu-spacer"></span>
          <button class="word-search" title="检索本书" aria-label="检索本书" @click="toggleReaderSearch">⌕</button>
          <span class="word-cloud">☁ 未上云</span>
          <div class="word-mode-switch" role="group" aria-label="阅读模式"><button class="active" @click="changeMode('word')">Word</button><button @click="changeMode('excel')">Excel</button></div>
          <button class="word-share" type="button" @click="shareCurrentChapter">分享本章</button>
          <WindowControls />
        </div>
        <div class="word-menubar" role="navigation" aria-label="Word 功能菜单"><span class="word-menu-icon">☰</span><strong>文件</strong><span class="active">开始</span><span>插入</span><span>页面布局</span><span>引用</span><span>审阅</span><span>视图</span><span>工具</span><span>会员专享</span></div>
          <div class="word-ribbon"><div class="word-ribbon-group word-quick-actions"><button disabled title="阅读模式只读">↶</button><button disabled title="阅读模式只读">↷</button><button disabled title="阅读模式只读">▣</button><button disabled title="阅读模式只读">▤</button><button disabled title="阅读模式只读">▥</button></div><div class="word-ribbon-group"><button class="word-ribbon-button" disabled title="阅读模式只读">格式刷</button><button class="word-ribbon-button" disabled title="阅读模式只读">粘贴</button><button class="word-ribbon-icon" disabled title="阅读模式只读">剪切</button><button class="word-ribbon-icon" disabled title="阅读模式只读">复制</button></div><div class="word-ribbon-group word-font-group"><select aria-label="字体"><option>宋体 (正文)</option></select><select aria-label="字号"><option>五号</option></select><button disabled title="阅读模式只读">加粗</button><button disabled title="阅读模式只读"><i>斜</i></button><button disabled title="阅读模式只读">下划线</button><button disabled title="阅读模式只读">颜色</button></div><div class="word-ribbon-group word-align-group"><button disabled title="阅读模式只读">项目符号</button><button disabled title="阅读模式只读">编号</button><button disabled title="阅读模式只读">减少缩进</button><button disabled title="阅读模式只读">增加缩进</button><button disabled title="阅读模式只读">左对齐</button><button disabled title="阅读模式只读">居中</button><button disabled title="阅读模式只读">右对齐</button><button disabled title="阅读模式只读">行距</button></div><div class="word-style-group"><button disabled title="阅读模式只读">正文</button><button disabled title="阅读模式只读">标题 1</button><button disabled title="阅读模式只读">标题 2</button><span>⌄</span></div><div class="word-ribbon-group word-tool-group"><button disabled title="阅读模式只读">样式集</button><button @click="toggleReaderSearch">查找替换</button><button disabled title="阅读模式只读">选择</button><button disabled title="阅读模式只读">排版</button><button disabled title="阅读模式只读">排列</button><button @click="toggleReaderSearch">本地搜索</button></div></div>
          <div ref="readerScroll" class="word-workspace" @scroll="onReaderScroll" @mouseup="captureTextSelection"><div v-if="chapterLoading || chapterLoadError" class="chapter-load-notice" :class="{ 'chapter-load-error': chapterLoadError }" role="status"><span v-if="chapterLoading" class="excel-spinner" aria-hidden="true"></span><span>{{ chapterLoadError || '正在读取章节…' }}</span><button v-if="chapterLoadError" type="button" @click="retryCurrentChapter">重试</button></div><div v-else class="word-page"><article class="reading-content" :class="`font-${settings.fontScale}`"><p class="chapter-kicker">{{ selectedBook.title }} / {{ String(selectedChapterIndex + 1).padStart(2, '0') }}</p><h1>{{ currentChapter?.title }}</h1><div class="rule"></div><div class="word-virtual-spacer" :style="{ height: wordTopSpacer + 'px' }"></div><p v-for="paragraph in wordVisibleParagraphs" :key="paragraph.index">{{ paragraph.text }}</p><div class="word-virtual-spacer" :style="{ height: wordBottomSpacer + 'px' }"></div><footer class="chapter-end"><span>— 本章结束 —</span></footer></article></div></div>
          <div class="word-status-bar"><span>页面 {{ selectedChapterIndex + 1 }} / {{ selectedBook.chapters.length }}</span><span>字数：{{ currentChapter?.content.length ?? 0 }}</span><span>拼写检查：关闭</span><span class="word-status-spacer"></span><span>阅读模式</span><span>100%</span></div>
        </div>
        </div>
      </section>

      <section v-if="view === 'settings'" class="page settings-page"><div class="page-heading compact"><div><p class="eyebrow">PREFERENCES</p><h1>阅读设置</h1><p class="heading-copy">让窗口、字体和阅读方式适合你的节奏。</p></div></div><div class="settings-grid"><div class="settings-card"><div class="settings-card-heading"><h2>阅读外观</h2><p>调整正文显示方式</p></div><label class="setting-row"><span><strong>默认阅读模式</strong><small>打开书籍时使用的页面外观</small></span><select v-model="settings.readerMode"><option value="word">Word 阅读</option><option value="excel">Excel 阅读</option></select></label><label class="setting-row"><span><strong>字体大小</strong><small>正文阅读字号</small></span><select v-model="settings.fontScale"><option value="small">小号</option><option value="medium">标准</option><option value="large">大号</option></select></label><label class="setting-row toggle-row"><span><strong>紧凑阅读</strong><small>隐藏侧栏，给正文更多空间</small></span><input v-model="settings.compactMode" type="checkbox" /></label></div><div class="settings-card"><div class="settings-card-heading"><h2>窗口与保存</h2><p>控制应用的工作方式</p></div><label class="setting-row toggle-row"><span><strong>自动保存进度</strong><small>滚动停止 500 毫秒后保存</small></span><input v-model="settings.autoSave" type="checkbox" /></label><label class="setting-row toggle-row"><span><strong>窗口置顶</strong><small>阅读时保持在其他窗口前</small></span><input v-model="settings.alwaysOnTop" type="checkbox" /></label><label class="setting-row toggle-row"><span><strong>关闭到托盘</strong><small>点击关闭时隐藏窗口，继续在托盘运行</small></span><input v-model="settings.closeToTray" type="checkbox" /></label><div class="backup-actions"><button class="secondary-button" type="button" @click="createBackup">导出备份</button><button class="secondary-button" type="button" @click="triggerRestore">恢复备份</button></div><div class="shortcut-list"><div class="shortcut-list-heading"><h3>快捷键</h3><button class="text-button" type="button" @click="restoreShortcutDefaults">恢复默认</button></div><div><span>老板键：显示 / 隐藏窗口</span><kbd>Ctrl Alt Shift Z</kbd></div><div><span>检索本书</span><kbd>Ctrl F</kbd></div><div><span>上一章 / 下一章</span><kbd>Alt ← / →</kbd></div><div><span>切换 Word 模式</span><kbd>Ctrl Alt 1</kbd></div><div><span>切换 Excel 模式</span><kbd>Ctrl Alt 2</kbd></div></div></div></div><div class="settings-card shortcut-editor-card"><div class="settings-card-heading"><h2>快捷键设置</h2><p>桌面版可以直接修改全局快捷键并检查冲突。</p></div><div v-if="shortcuts.length" class="shortcut-editor-list"><label v-for="shortcut in shortcuts" :key="shortcut.action" class="shortcut-editor-row"><span><strong>{{ shortcutLabel(shortcut.action) }}</strong><small>{{ shortcut.action }}</small></span><input v-model="shortcut.shortcut" aria-label="快捷键" @change="saveShortcut(shortcut)" /><input v-model="shortcut.enabled" type="checkbox" aria-label="启用快捷键" @change="saveShortcut(shortcut)" /></label></div><p v-else class="shortcut-editor-empty">浏览器预览使用页面内置快捷键；打开桌面版后可以编辑老板键和全局快捷键。</p></div></section>
      <section v-if="view === 'about'" class="page settings-page version-page"><div class="page-heading compact"><div><p class="eyebrow">OFFICE READER</p><h1>软件更新</h1><p class="heading-copy">查看当前版本，并检查是否有可用更新。</p></div></div><div class="version-summary"><div class="version-mark">OR</div><div><h2>Office Reader</h2><p>当前版本 <strong>v{{ version }}</strong></p></div></div><UpdateSettings :before-install="saveCurrentProgress" /></section>
      <AnnotationPanel v-if="annotationOpen && annotationBook" :book="annotationBook" :favorite="annotationFavorite" :tags="annotationTags" :notes="annotationNotes" :current-chapter-id="currentChapter?.id" :current-chapter-title="currentChapter?.title" :initial-note="annotationInitialNote" :initial-anchor="annotationInitialAnchor" @close="closeAnnotations" @toggle-favorite="toggleAnnotationFavorite" @save-tags="saveAnnotationTags" @save-note="saveAnnotationNote" @locate-note="locateNote" @delete-note="deleteAnnotationNote" @rename-book="renameBook(annotationBook)" />
      <div v-if="toast" class="toast"><AppIcon name="check" size="16" />{{ toast }}</div>
    </main>
  </div>
</template>
