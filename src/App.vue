<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue'
import AppIcon from './components/AppIcon.vue'
import WindowControls from './components/WindowControls.vue'
import WindowResizeHandles from './components/WindowResizeHandles.vue'
import UpdateSettings from './components/UpdateSettings.vue'
import ReaderToolbar from './components/ReaderToolbar.vue'
import ReaderNavigation from './components/ReaderNavigation.vue'
import ChapterDirectory from './components/ChapterDirectory.vue'
import LibraryToolbar from './components/LibraryToolbar.vue'
import ResumeReading from './components/ResumeReading.vue'
import { useBookshelf } from './composables/useBookshelf'
import BookCard from './components/BookCard.vue'
import SourceBrowser from './components/SourceBrowser.vue'
import ReaderPreferences from './components/ReaderPreferences.vue'
import { useActionLoading } from './composables/useActionLoading'
import AnnotationPanel from './components/AnnotationPanel.vue'
import { useImporter } from './composables/useImporter'
import { useImportDrop } from './composables/useImportDrop'
import { useSourceImport } from './composables/useSourceImport'
import { useAnnotations } from './composables/useAnnotations'
import { useLibrarySearch } from './composables/useLibrarySearch'
import { useReaderSearch } from './composables/useReaderSearch'
import { useReaderLocator, type Destination } from './composables/useReaderLocator'
import { createNoteAnchor } from './composables/useNoteAnchor'
import { version } from '../package.json'
import { useWordLayout } from './composables/useWordLayout'
import { useNoteNavigation } from './composables/useNoteNavigation'
import { Book, ReaderMode, ReaderSettings, deleteBookContent, loadBooks, loadProgress, loadSettings, progressFor, saveBookContent, saveBooks, saveProgress, saveSettings, now, ReadingPosition } from './data/reader'
import { loadDesktopLibrary } from './data/desktopLibrary'
import { useSourceCache } from './composables/useSourceCache'
import { sourceDirectory, useBookUpdates } from './composables/useBookUpdates'
import { splitReadableLine } from './data/excelLayout'
import { invokeCommand, isTauriRuntime } from './data/tauri'
import type { NoteAnchor, SourceChapter, SourceSearchBook, ShortcutDefinition } from './data/tauri'
type View = 'library' | 'reader' | 'settings' | 'about'
type VisibleExcelRow = { index: number; text: string }
type ImportEvent = { import_id: string; progress: number; message: string }
const books = ref<Book[]>(loadBooks())
const progress = ref<ReadingPosition[]>(loadProgress())
const settings = ref<ReaderSettings>(loadSettings())
const shortcuts = ref<ShortcutDefinition[]>([])
const bossKeys = computed(() => shortcuts.value.find(item => item.action === 'toggle-window' && item.enabled)
  ?.shortcut.replace('CommandOrControl', 'Ctrl').split('+') ?? [])
const view = ref<View>('library')
const sourceOpen = ref(false)
const sourceInput = ref<HTMLInputElement | null>(null)
const { library: sourceLibrary, report: sourceReport, importSource: mergeSourceFile, clearImported } = useSourceImport()
const selectedBookId = ref<string | null>(null)
const selectedChapterIndex = ref(0)
const libraryInput = ref<HTMLInputElement | null>(null)
const chapterDirectoryOpen = ref(window.innerWidth > 900)
const scrollPercent = ref(0)
const { actionLoading, actionLoadingLabel, withActionLoading } = useActionLoading()
const excelSelectedRow = ref(0)
const excelSelectedColumn = ref('A')
const excelColumns = Array.from({ length: 26 }, (_, index) => String.fromCharCode(65 + index))
const excelViewportWidth = shallowRef(900)
const excelContentColumnWidth = computed(() => Math.max(280, Math.min(840, excelViewportWidth.value - 34)))
const excelDisplayRows = shallowRef<string[]>([])
const excelTotalRows = computed(() => Math.max(excelDisplayRows.value.length + 1,
  Math.floor((excelViewportHeight.value - excelHeaderHeight) / excelRowHeight.value)))
const excelLoading = shallowRef(false)
const excelLoadPercent = shallowRef(0)
const chapterLoading = ref(false)
const chapterLoadError = ref('')
const excelScrollTop = shallowRef(0)
const excelViewportHeight = shallowRef(0)
const excelReadingFontSize = computed(() => Math.max(10, Number(settings.value.excelFontSize || 12)))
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
const selectedQuote = shallowRef('')
const selectedAnchor = shallowRef<NoteAnchor | null>(null)
let toastTimer: ReturnType<typeof setTimeout> | undefined
let saveTimer: ReturnType<typeof setTimeout> | undefined
let unlistenTray: (() => void) | undefined
let excelLoadVersion = 0
let excelRestorePercent = 0
let chapterLoadVersion = 0
const selectedBook = computed(() => books.value.find((book) => book.id === selectedBookId.value) ?? null)
const currentChapter = computed(() => selectedBook.value?.chapters[selectedChapterIndex.value] ?? null)
const {
  paragraphs, lineHeight: wordLineHeight, paragraphHeights: wordParagraphHeights, paragraphPrefix: wordParagraphPrefix,
  visibleParagraphs: wordVisibleParagraphs, topSpacer: wordTopSpacer, bottomSpacer: wordBottomSpacer,
  syncViewport: syncWordViewport,
} = useWordLayout({ chapter: currentChapter, fontScale: computed(() => settings.value.fontScale), readerScroll })
const currentBookPercent = computed(() => {
  if (!selectedBook.value || !selectedBook.value.chapters.length) return 0
  if (selectedChapterIndex.value === selectedBook.value.chapters.length - 1 && scrollPercent.value >= 100) return 100
  return Math.min(99, Math.round(((selectedChapterIndex.value + scrollPercent.value / 100) / selectedBook.value.chapters.length) * 100))
})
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
  excelViewportWidth.value = readerScroll.value.clientWidth
}

function nextFrame() {
  return new Promise<void>((resolve) => window.requestAnimationFrame(() => resolve()))
}

async function loadExcelRows(chapter: Book['chapters'][number], restorePercent?: number) {
  const version = ++excelLoadVersion
  excelRestorePercent = restorePercent ?? savedPercent(chapter)
  if (saveTimer) { clearTimeout(saveTimer); saveTimer = undefined }
  excelLoading.value = true
  excelLoadPercent.value = 0
  excelDisplayRows.value = []

  await nextTick()
  if (version !== excelLoadVersion) return
  if (readerScroll.value) readerScroll.value.scrollTop = 0
  syncExcelViewport()
  await nextFrame()
  if (version !== excelLoadVersion) return

  const text = chapter.content
  const sourceLines = text.replace(/\r\n?/g, '\n').split('\n')
  const charsPerExcelRow = Math.max(8, Math.floor((excelContentColumnWidth.value - 40) / (excelReadingFontSize.value * 1.3)))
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
  excelLoadPercent.value = 100
  await nextTick()
  // Let the virtual grid lay out before restoring its scroll range.
  await nextFrame()
  if (version !== excelLoadVersion) return
  const viewport = readerScroll.value
  if (viewport) viewport.scrollTop = Math.max(0, viewport.scrollHeight - viewport.clientHeight) * excelRestorePercent / 100
  scrollPercent.value = excelRestorePercent
  syncExcelViewport()
  excelLoading.value = false
  applyLocation(chapter)
}

function showToast(message: string) {
  toast.value = message
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = setTimeout(() => { toast.value = '' }, 2600)
}

const annotations = useAnnotations({ books, showToast })
const { query, sortBy, favoriteOnly, tagFilter, stateFilter, libraryView, compactSidebar, stateFor, chapterFor,
  resumeBook, availableTags, filtersActive, filteredBooks, scopedBooks, resetFilters } = useBookshelf(books, progress, annotations)
const annotationTags = computed(() => annotationBook.value ? annotations.tagsFor(annotationBook.value.id) : [])
const annotationNotes = computed(() => annotationBook.value ? annotations.notesByBook.value[annotationBook.value.id] ?? [] : [])
const annotationFavorite = computed(() => annotationBook.value ? annotations.isFavorite(annotationBook.value.id) : false)

async function openAnnotations(book: Book, quote = '', anchor?: NoteAnchor) {
  annotationBook.value = book
  selectedQuote.value = ''
  annotationOpen.value = true
  annotationInitialNote.value = quote ? '【原文摘录】\n' + quote + '\n\n' : ''
  annotationInitialAnchor.value = anchor ?? null
  await withActionLoading('加载批注', () => annotations.loadNotes(book.id))
}

function closeAnnotations() {
  annotationOpen.value = false
  annotationBook.value = null
  annotationInitialNote.value = ''
  annotationInitialAnchor.value = null
}

function captureTextSelection() {
  selectedQuote.value = ''
  selectedAnchor.value = null
  const selection = window.getSelection()
  const chapter = currentChapter.value
  if (!selection?.rangeCount || !chapter || !readerScroll.value) return
  const range = selection.getRangeAt(0)
  if (!readerScroll.value.contains(range.commonAncestorContainer)) return
  const text = selection.toString().trim()
  if (!text) return
  if (text.length > 2000) { showToast('摘录请控制在 2000 字以内'); return }
  selectedQuote.value = text
  selectedAnchor.value = createNoteAnchor(chapter.content, text, selectionStart(chapter.content, range))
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

async function saveShortcut(shortcut: ShortcutDefinition) {
  if (!isTauriRuntime()) {
    showToast('快捷键修改需要桌面版运行时')
    return
  }
  return withActionLoading('保存快捷键', async () => {
    try {
      const updated = await invokeCommand<ShortcutDefinition>('update_shortcut', { shortcut })
      if (updated) {
        const index = shortcuts.value.findIndex((entry) => entry.action === updated.action)
        if (index >= 0) shortcuts.value.splice(index, 1, updated)
        else shortcuts.value.push(updated)
        showToast('快捷键已更新')
        return updated
      }
    } catch (error) {
      showToast(error instanceof Error ? error.message : '快捷键更新失败')
    }
  })
}

async function openBook(book: Book, destination?: Destination) {
  const index = destination ? book.chapters.findIndex(chapter => chapter.id === destination.chapterId) : chapterFor(book)
  if (index < 0) { showToast('未找到对应章节'); return }
  if (view.value === 'reader' && book.id === selectedBookId.value) {
    selectChapter(index, destination)
    return
  }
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
    queueLocation(destination)
    selectedChapterIndex.value = index
    if (window.innerWidth <= 900) chapterDirectoryOpen.value = false
    book.lastOpenedAt = now()
    if (book.newChapters) delete book.newChapters
    saveBooks(books.value)
    view.value = 'reader'
    await nextTick()
    if (readerScroll.value) readerScroll.value.scrollTop = 0
    syncExcelViewport()
  })
}

function goToLibrary(finished = false) {
  void saveCurrentProgress(finished).catch(() => showToast('阅读进度保存失败，请重试'))
  closeReaderSearch()
  queueLocation()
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
      if (progressSaveFailed) showToast('已切换阅读模式，但阅读进度保存失败')
    } catch (error) {
      const message = error instanceof Error ? error.message : '模式切换失败，请重试'
      showToast(progressSaveFailed ? `${message}；阅读进度也未保存` : message)
    }
  })
}

function selectChapter(index: number, destination?: Destination) {
  if (!selectedBook.value) return
  void saveCurrentProgress().catch(() => showToast('阅读进度保存失败，请重试'))
  queueLocation(destination)
  const sameChapter = selectedChapterIndex.value === index
  selectedChapterIndex.value = Math.max(0, Math.min(index, selectedBook.value.chapters.length - 1))
  scrollPercent.value = 0
  excelSelectedRow.value = 0
  nextTick(() => {
    if (readerScroll.value) readerScroll.value.scrollTop = 0
    syncExcelViewport()
    if (sameChapter && currentChapter.value && !chapterLoading.value && !excelLoading.value) applyLocation(currentChapter.value)
  })
}

function moveChapter(offset: number) {
  if (!selectedBook.value) return
  const next = selectedChapterIndex.value + offset
  if (next < 0 || next >= selectedBook.value.chapters.length) { showToast(offset > 0 ? '已经是最后一章' : '已经是第一章'); return }
  selectChapter(next)
}

async function saveCurrentProgress(finished = false) {
  if (saveTimer) { clearTimeout(saveTimer); saveTimer = undefined }
  if (view.value !== 'reader' || !selectedBook.value || !currentChapter.value || chapterLoading.value || excelLoading.value || chapterLoadError.value) return
  const viewport = readerScroll.value
  if (finished) scrollPercent.value = 100
  else if (viewport) {
    const range = viewport.scrollHeight - viewport.clientHeight
    if (range > 0) scrollPercent.value = viewport.scrollTop >= range - .5 ? 100 : viewport.scrollTop / range * 100
  }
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
  if (chapterLoading.value || excelLoading.value) return
  const target = event.target as HTMLElement
  if (settings.value.readerMode === 'excel') {
    excelScrollTop.value = target.scrollTop
    excelViewportHeight.value = target.clientHeight
  }
  const max = target.scrollHeight - target.clientHeight
  syncWordViewport(target)
  if (max > 0) scrollPercent.value = target.scrollTop >= max - .5 ? 100 : target.scrollTop / max * 100
  if (settings.value.readerMode === 'excel' && excelTotalRows.value) {
    const row = Math.floor(target.scrollTop / excelRowHeight.value)
    const match = highlighted.value + 1
    const visible = match >= row && (match + 1) * excelRowHeight.value <= target.scrollTop + target.clientHeight - excelHeaderHeight
    excelSelectedRow.value = highlighted.value >= 0 && visible ? match : Math.min(excelTotalRows.value - 1, row)
  }
  if (settings.value.autoSave) {
    if (saveTimer) clearTimeout(saveTimer)
    saveTimer = setTimeout(() => { void saveCurrentProgress().catch(() => showToast('阅读进度保存失败，请重试')) }, 500)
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

function openSourceBrowser() {
  sourceReport.value = ''
  sourceOpen.value = true
}

async function openSourceBook(book: Book) {
  sourceOpen.value = false
  await openBook(book)
}

async function addSourceBook(result: SourceSearchBook, chapters: SourceChapter[]) {
  try {
    const timestamp = now()
    const book: Book = {
      id: 'source-' + result.id, title: result.title, author: result.author, sourcePath: '在线书源 · 七猫', sourceType: 'Source', sourceId: result.id, sourceName: '七猫', coverUrl: result.cover_url,
      totalChars: Number(result.words ?? 0), currentPercent: 0, createdAt: timestamp, updatedAt: timestamp, lastOpenedAt: timestamp,
      contentStorage: 'indexeddb', checkedAt: Date.now(),
      chapters: sourceDirectory('source-' + result.id, chapters),
    }
    const next = [book, ...books.value]
    saveBooks(next)
    books.value = next
    showToast('已加入《' + book.title + '》，共 ' + book.chapters.length + ' 章')
    await openSourceBook(book)
  } catch (error) { showToast(error instanceof Error ? error.message : '加入书库失败') }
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

async function deleteBook(book: Book) {
  if (!window.confirm(`确定从书库移除《${book.title}》吗？书籍的笔记和阅读记录也会移除。`)) return
  await withActionLoading('移除书籍', async () => {
    try {
      if (book.contentStorage === 'tauri') await invokeCommand('delete_book', { bookId: book.id })
      else if (book.sourceType === 'Source') await sourceCache.clear(book)
      else if (book.contentStorage === 'indexeddb') await deleteBookContent(book.id)
      books.value = books.value.filter((entry) => entry.id !== book.id)
      progress.value = progress.value.filter((entry) => entry.bookId !== book.id)
      annotations.removeBook(book.id)
      saveBooks(books.value)
      saveProgress(progress.value)
      if (annotationBook.value?.id === book.id) closeAnnotations()
      if (selectedBookId.value === book.id) { selectedBookId.value = null; closeReaderSearch(); view.value = 'library' }
      showToast('书籍已从书库移除')
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : '移除失败，请重试')
    }
  })
}

function savedPercent(chapter: Book['chapters'][number]) {
  const book = selectedBook.value
  if (!book) return 0
  const saved = progressFor(progress.value, book.id, chapter.id)
  if (saved) {
    const byOffset = saved.charOffset / Math.max(1, chapter.content.length) * 100
    const byPercent = saved.percent * book.chapters.length - selectedChapterIndex.value * 100
    // For very short text a rounded character offset can lose several percentage points.
    if (chapter.content.length < 100 && byPercent >= 0 && byPercent <= 100) return byPercent
    return byOffset
  }
  // Some older entries only have an overall percentage.
  if (progress.value.some(entry => entry.bookId === book.id)) return 0
  return Math.min(100, Math.max(0, book.currentPercent * book.chapters.length - selectedChapterIndex.value * 100))
}

async function setupTauriEvents() {
  if (!isTauriRuntime()) return
  const { listen } = await import('@tauri-apps/api/event')
  const unlistenExitRequested = await listen('app-exit-requested', async () => {
    await saveCurrentProgress().catch(() => undefined)
    await invokeCommand('finalize_exit')
  })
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
  if (isTauriRuntime()) await loadDesktopLibrary(books, progress, settings, shortcuts)
  await annotations.load()
}

const {
  importFiles, importBusy, importing, importProgress, importMessage, activeImportId, encodingDialogOpen, importEncoding,
  triggerImport, cancelImport, createBackup, restoreShortcutDefaults, triggerRestore, exportOffice, onBackupFileChange,
  onFileChange, confirmImportEncoding, cancelImportEncoding,
} = useImporter({
  books, progress, settings, shortcuts, importInput, backupInput, sourceInput, openBook, hydrateDesktopLibrary, withActionLoading, afterRestore: async () => { await annotations.load() }, showToast,
  async importSource(file) {
    const fromLibrary = !sourceOpen.value
    await mergeSourceFile(file)
    if (fromLibrary && view.value === 'library') sourceOpen.value = true
  },
})
const dropTarget = useImportDrop(() => {
  if (importBusy.value || annotationOpen.value || encodingDialogOpen.value) return null
  if (sourceOpen.value) return 'sources'
  return view.value === 'library' ? 'library' : null
}, importFiles, showToast)

const sourceCache = useSourceCache(books, settings, chapterFor, showToast)
const { ensureChapterContent, statuses } = sourceCache
const { online, checking, report: updateReport, failure: updateFailure, check: checkBooks } = useBookUpdates(books, settings)

const { results: librarySearchResults, loading: librarySearchLoading, active: librarySearchActive, error: librarySearchError, openResult: openLibrarySearchResult } = useLibrarySearch({
  query,
  books: scopedBooks,
  filtered: filtersActive,
  openBook,
  showToast,
  ensureChapterContent,
})

const matchingBookCount = computed(() => new Set([
  ...filteredBooks.value.map((book) => book.id), ...librarySearchResults.value.map((result) => result.book_id),
]).size)


const { queue: queueLocation, apply: applyLocation, highlighted, selectionStart } = useReaderLocator({
  readerScroll, paragraphs, readerMode: computed(() => settings.value.readerMode),
  wordParagraphHeights, wordParagraphPrefix, excelDisplayRows, excelRowHeight, excelHeaderHeight,
})

const { locateNote } = useNoteNavigation({ annotationBook, openBook, close: closeAnnotations, showToast })

const { query: readerSearchQuery, results: readerSearchResults, open: readerSearchOpen, loading: readerSearchLoading, error: readerSearchError, toggle: toggleReaderSearch, close: closeReaderSearch, search: searchCurrentBook, jump: jumpToSearchResult } = useReaderSearch({
  selectedBook,
  readerSearchInput,
  ensureChapterContent,
  selectMatch(index, offset) {
    const chapter = selectedBook.value?.chapters[index]
    if (chapter) selectChapter(index, { chapterId: chapter.id, offset })
  },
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
      if (book.sourceType === 'Source') void sourceCache.preload(book, chapter.index)
      if (mode === 'excel') await loadExcelRows(chapter)
      else {
        await nextTick()
        syncWordViewport()
        await nextTick()
        const viewport = readerScroll.value
        if (version !== chapterLoadVersion || !viewport) return
        scrollPercent.value = savedPercent(chapter)
        viewport.scrollTop = Math.max(0, viewport.scrollHeight - viewport.clientHeight) * scrollPercent.value / 100
        applyLocation(chapter)
      }
    } catch (error) {
      if (version !== chapterLoadVersion) return
      chapterLoadError.value = error instanceof Error ? error.message : typeof error === 'string' ? error : '章节读取失败，请重试'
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
  if (event.defaultPrevented || annotationOpen.value || sourceOpen.value || encodingDialogOpen.value || event.isComposing) return
  const isTyping = target?.tagName === 'SELECT' || target?.tagName === 'INPUT' || target?.tagName === 'TEXTAREA' || target?.isContentEditable
  if (view.value === 'library' && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    libraryInput.value?.focus()
    libraryInput.value?.select()
    return
  }
  if (event.key === 'Escape' && readerSearchOpen.value) { event.preventDefault(); closeReaderSearch(); return }
  if (event.ctrlKey && event.key.toLowerCase() === 'f' && view.value === 'reader') { event.preventDefault(); toggleReaderSearch(); return }
  if (view.value === 'reader' && readerScroll.value && !isTyping && !readerSearchOpen.value
    && !event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey
    && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
    event.preventDefault()
    const step = settings.value.readerMode === 'excel' ? excelRowHeight.value : Math.round(wordLineHeight.value)
    readerScroll.value.scrollTop += event.key === 'ArrowDown' ? step : -step
    return
  }
  if (!isTyping && view.value === 'reader' && event.altKey && !event.ctrlKey && !event.shiftKey && event.code === 'ArrowLeft') { event.preventDefault(); moveChapter(-1); return }
  if (!isTyping && view.value === 'reader' && event.altKey && !event.ctrlKey && !event.shiftKey && event.code === 'ArrowRight') { event.preventDefault(); moveChapter(1); return }
  if (event.ctrlKey && event.altKey && event.code === 'Digit1') { event.preventDefault(); changeMode('word') }
  if (event.ctrlKey && event.altKey && event.code === 'Digit2') { event.preventDefault(); changeMode('excel') }
  if (event.ctrlKey && event.altKey && event.code === 'Space') {
    event.preventDefault()
    if (view.value === 'reader') goToLibrary()
    else if (resumeBook.value) void openBook(resumeBook.value)
    else showToast('请先从书库打开一本书')
  }
  if (event.key === 'Escape' && view.value === 'reader' && settings.value.compactMode) settings.value.compactMode = false
}

let readerResizeObserver: ResizeObserver | undefined
watch(readerScroll, (element) => {
  readerResizeObserver?.disconnect()
  if (!element) return
  readerResizeObserver = new ResizeObserver(syncExcelViewport)
  readerResizeObserver.observe(element)
}, { flush: 'post' })
watch([excelContentColumnWidth, excelReadingFontSize], () => {
  if (view.value !== 'reader' || settings.value.readerMode !== 'excel' || chapterLoading.value || !currentChapter.value?.content) return
  void loadExcelRows(currentChapter.value, excelLoading.value ? excelRestorePercent : scrollPercent.value)
})
onBeforeUnmount(() => readerResizeObserver?.disconnect())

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
watch([currentChapter, () => settings.value.readerMode, view], ([chapter, mode]) => {
  const version = ++chapterLoadVersion
  sourceCache.stopPrefetch()
  selectedQuote.value = ''
  selectedAnchor.value = null
  highlighted.value = -1
  scrollPercent.value = 0
  excelSelectedRow.value = 0
  excelLoadVersion += 1
  excelLoading.value = false
  if (view.value === 'reader' && chapter) void prepareChapter(chapter, mode, version)
  else chapterLoading.value = false
})
function saveOnPageHide() {
  if (settings.value.autoSave) void saveCurrentProgress().catch(() => showToast('阅读进度保存失败，请重试'))
}

onMounted(() => {
  window.addEventListener('pagehide', saveOnPageHide)
  window.addEventListener('keydown', handleShortcut)
  void hydrateDesktopLibrary().catch((reason) => showToast(reason instanceof Error ? reason.message : '书库加载失败，请重启后重试'))
  void setupTauriEvents().catch((reason) => showToast(reason instanceof Error ? reason.message : '桌面事件连接失败，请重启后重试'))
})
onBeforeUnmount(() => { excelLoadVersion += 1; window.removeEventListener('keydown', handleShortcut); window.removeEventListener('pagehide', saveOnPageHide); unlistenTray?.(); void saveCurrentProgress().catch(() => undefined); if (toastTimer) clearTimeout(toastTimer); if (saveTimer) clearTimeout(saveTimer) })
</script>
<template>
  <div class="app-shell" :class="[settings.colorTheme, settings.readerMode, { 'is-compact': settings.compactMode, 'reader-view': view === 'reader', 'word-reader': view === 'reader' && settings.readerMode === 'word', 'excel-reader-view': view === 'reader' && settings.readerMode === 'excel' }]">
    <WindowResizeHandles />
    <div v-if="dropTarget" class="import-drop" role="status">
      <AppIcon name="upload" size="32" /><strong>{{ dropTarget === 'sources' ? '松开导入 JSON 书源或书单' : '松开导入书库' }}</strong>
      <span v-if="dropTarget === 'library'">文档加入我的书库，JSON 导入在线书源</span>
    </div>
    <input ref="sourceInput" type="file" multiple accept=".json,application/json" hidden @change="onFileChange" />
    <input ref="backupInput" type="file" accept=".json,application/json" hidden @change="onBackupFileChange" />
    <aside class="side-rail" :class="{ collapsed: compactSidebar }">
      <div class="brand">
        <div class="brand-mark"><AppIcon name="open-book" size="24" /></div><div v-if="!compactSidebar" class="brand-copy"><strong>Office Reader</strong></div>
        <button class="rail-toggle" type="button" :aria-label="compactSidebar ? '展开侧栏' : '收起侧栏'" :title="compactSidebar ? '展开侧栏' : '收起侧栏'" :aria-expanded="!compactSidebar" @click="compactSidebar = !compactSidebar"><AppIcon :name="compactSidebar ? 'chevron' : 'back'" size="16" /></button>
      </div>
      <nav class="main-nav" aria-label="主导航">
        <button aria-label="我的书库" title="我的书库" :class="{ active: view === 'library' && !sourceOpen }" @click="sourceOpen = false; view = 'library'"><AppIcon name="library" /><span v-if="!compactSidebar">我的书库</span><em v-if="!compactSidebar">{{ books.length }}</em></button>
        <button v-if="resumeBook" aria-label="正在阅读" :title="`继续阅读《${resumeBook.title}》`" @click="openBook(resumeBook)"><AppIcon name="open-book" /><span v-if="!compactSidebar">正在阅读</span></button>
        <button aria-label="在线书源" title="在线书源" :class="{ active: sourceOpen }" @click="openSourceBrowser"><AppIcon name="search" /><span v-if="!compactSidebar">在线书源</span></button>

        <button aria-label="阅读设置" title="阅读设置" :class="{ active: view === 'settings' }" @click="sourceOpen = false; view = 'settings'"><AppIcon name="settings" /><span v-if="!compactSidebar">阅读设置</span></button>
      </nav>
      <div class="rail-footer">

        <button class="rail-version" :class="{ active: view === 'about' }" :aria-label="`软件更新，当前版本 ${version}`" @click="sourceOpen = false; view = 'about'">
          <AppIcon name="download" />
          <span v-if="!compactSidebar" class="rail-version-copy"><strong>软件更新</strong><small>当前版本 v{{ version }}</small></span>
        </button>
        <div v-if="!compactSidebar && bossKeys.length" class="shortcut-hint"><span>老板键</span><kbd v-for="key in bossKeys" :key="key">{{ key }}</kbd></div>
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
        <div v-if="view === 'library'" class="search-field" @mousedown.stop>
          <AppIcon name="search" size="17" />
          <input ref="libraryInput" v-model="query" @keydown.esc.stop.prevent="query = ''" type="search" autocomplete="off" placeholder="搜索书名、作者或正文" aria-label="搜索书名、作者或正文" />
          <button v-if="query" class="search-clear" type="button" aria-label="清除搜索" @click="query = ''"><AppIcon name="close" size="14" /></button>
          <kbd v-else>Ctrl F</kbd>
        </div>
        <div v-else class="breadcrumbs"><span>Office Reader</span><AppIcon name="chevron" size="14" /><strong>{{ view === 'about' ? '软件更新' : '阅读设置' }}</strong></div>
        <div class="top-actions" @mousedown.stop>
          <button class="icon-button" :aria-label="settings.colorTheme === 'light' ? '切换深色' : '切换浅色'" :title="settings.colorTheme === 'light' ? '切换深色' : '切换浅色'" @click="settings.colorTheme = settings.colorTheme === 'light' ? 'dark' : 'light'"><AppIcon :name="settings.colorTheme === 'light' ? 'moon' : 'sun'" /></button>
          <WindowControls />
        </div>
      </header>

      <section v-if="view === 'library'" class="page library-page">
        <LibraryToolbar v-model:query="query" v-model:favorite-only="favoriteOnly" v-model:tag-filter="tagFilter"
          v-model:state-filter="stateFilter" v-model:sort-by="sortBy" v-model:library-view="libraryView"
          :count="books.length" :visible-count="matchingBookCount" :available-tags="availableTags"
          @import="triggerImport()" @browse="openSourceBrowser" @reset="resetFilters">
          <ResumeReading v-if="resumeBook && !filtersActive && !librarySearchActive" :book="resumeBook"
            :chapter-index="chapterFor(resumeBook)" @resume="openBook(resumeBook)" />
        </LibraryToolbar>
        <div v-if="online.length && isTauriRuntime()" class="library-updates">
          <span role="status" :title="updateFailure">{{ checking ? '正在检查新章节…' : updateReport || online.length + ' 本在线书籍' }}</span>
          <button type="button" class="text-button" :disabled="checking" @click="checkBooks()">检查新章节</button>
        </div>
        <input ref="importInput" type="file" multiple accept=".json,.txt,.md,.markdown,.html,.htm,.epub,.docx,.xlsx,text/plain,text/markdown,text/html,application/epub+zip,application/vnd.openxmlformats-officedocument.wordprocessingml.document,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" hidden @change="onFileChange" />
        <div v-if="librarySearchActive" class="library-search-meta" role="status" aria-live="polite"><span v-if="librarySearchLoading" class="action-loading-spinner" aria-hidden="true"></span>{{ librarySearchLoading ? '正在检索书名、章节和正文…' : '全文搜索：' + librarySearchResults.length + (librarySearchResults.length >= 30 ? '+ 条结果' : ' 条结果') }}</div>
        <p v-if="librarySearchError" class="library-search-error" role="alert">{{ librarySearchError }}</p>
        <div v-if="librarySearchActive && librarySearchResults.length" class="reader-search-results library-search-results"><button v-for="result in librarySearchResults" :key="result.chapter_id" type="button" class="reader-search-result" @click="openLibrarySearchResult(result)"><span>{{ result.book_title }} · {{ result.chapter_title }}</span><strong>{{ result.excerpt }}</strong></button></div>
        <div v-if="filteredBooks.length" class="book-grid" :class="{ 'book-list': libraryView === 'list' }"><BookCard v-for="book in filteredBooks" :key="book.id" :book="book" :state="stateFor(book)" @tag="tagFilter = $event" :favorite="annotations.isFavorite(book.id)" :tags="annotations.tagsFor(book.id)" @open="openBook(book)" @favorite="void withActionLoading('保存收藏', () => annotations.toggleFavorite(book.id))" @annotate="openAnnotations(book)" :cache="statuses[book.id]" @cache="sourceCache.action(book, $event)" @export="exportOffice(book, $event)" @delete="deleteBook(book)" /></div>
        <div v-else-if="!librarySearchResults.length && !librarySearchLoading && !librarySearchError" class="empty-state">
          <div class="empty-mark"><AppIcon name="open-book" size="28" /></div>
          <h2>{{ query ? '没有找到匹配书籍' : filtersActive ? '没有符合筛选的书籍' : '书库还是空的' }}</h2>
          <p>{{ query ? '换个书名、作者或正文关键词试试。' : filtersActive ? '清除筛选，查看全部书籍。' : '将文档拖到这里，或点击下方按钮导入。' }}</p>
          <button v-if="query || filtersActive" class="secondary-button" @click="query = ''; resetFilters()">查看全部书籍</button>
          <button v-else class="primary-button" @click="triggerImport()"><AppIcon name="plus" size="17" />导入文档</button>
        </div>
      </section>

      <SourceBrowser v-if="sourceOpen" v-model:mode="settings.sourceMode" :books="books" :library="sourceLibrary" :report="sourceReport" :busy="importBusy"
        @import="triggerImport(true)" @clear="clearImported" @close="sourceOpen = false" @open="openSourceBook" @add="addSourceBook" />

      <section v-if="view === 'reader' && selectedBook" class="reader-page">
        <ReaderToolbar v-model="settings" v-model:directory="chapterDirectoryOpen" :title="selectedBook.title"
          :has-quote="!!selectedQuote" :favorite="annotations.isFavorite(selectedBook.id)" :cache="statuses[selectedBook.id]"
          @back="goToLibrary()" @mode="changeMode" @search="toggleReaderSearch" @share="shareCurrentChapter"
          @annotate="openAnnotations(selectedBook, selectedQuote, selectedAnchor ?? undefined)"
          @favorite="annotations.toggleFavorite(selectedBook.id)" @download="sourceCache.action(selectedBook, $event)" />
        <div v-if="readerSearchOpen" class="reader-search-panel" role="dialog" aria-label="检索本书">
          <div class="reader-search-head"><strong>检索本书</strong><button type="button" aria-label="关闭检索" @click="closeReaderSearch">×</button></div>
          <div class="reader-search-input"><AppIcon name="search" size="16" /><input ref="readerSearchInput" v-model="readerSearchQuery" placeholder="输入关键词" aria-label="检索关键词" @keydown.enter="searchCurrentBook" @keydown.escape="closeReaderSearch" /><button type="button" @click="searchCurrentBook">检索</button></div>
          <div class="reader-search-meta"><span v-if="readerSearchLoading" class="action-loading-spinner" aria-hidden="true"></span>{{ readerSearchLoading ? '正在检索章节…' : readerSearchQuery ? `${readerSearchResults.length}${readerSearchResults.length >= 80 ? '+' : ''} 条结果` : '支持检索书名、章节和正文' }}</div>
          <div v-if="readerSearchError" class="reader-search-empty">{{ readerSearchError }}</div>
          <div v-else class="reader-search-results"><button v-for="(result, index) in readerSearchResults" :key="`${result.chapterIndex}-${result.matchOffset}-${index}`" type="button" class="reader-search-result" @click="jumpToSearchResult(result)"><span>{{ result.chapterTitle }}</span><strong>{{ result.excerpt }}</strong></button></div>
        </div>
        <div class="reader-layout" :style="{
          '--word-font': settings.wordFontFamily || undefined, '--reading-weight': settings.textBold ? 700 : 400,
          '--reading-style': settings.textItalic ? 'italic' : 'normal', '--reading-align': settings.textAlign,
          '--reading-decoration': settings.textUnderline ? 'underline' : 'none',
        }">
        <ChapterDirectory v-if="chapterDirectoryOpen && !settings.compactMode" :key="selectedBook.id" :book="selectedBook" :selected-index="selectedChapterIndex" :percent="currentBookPercent" @select="selectChapter" @close="chapterDirectoryOpen = false" />
        <div v-if="settings.readerMode === 'excel'" class="excel-shell" :style="{ '--excel-content-width': excelContentColumnWidth + 'px' }">
          <div v-if="!settings.compactMode" class="excel-formula-bar"><span class="excel-name-box">{{ excelSelectedColumn }}{{ excelSelectedRow + 1 }}</span><span class="excel-fx">fx</span><div class="excel-formula-input">{{ excelFormula }}</div><div v-if="chapterLoading || excelLoading" class="excel-loading" role="status" aria-live="polite"><span class="excel-spinner" aria-hidden="true"></span><span>{{ chapterLoading ? '正在读取章节' : `加载中 ${excelLoadPercent}%` }}</span></div></div>
          <div ref="readerScroll" class="excel-workspace" @scroll="onReaderScroll" @mouseup="captureTextSelection">
            <div v-if="chapterLoadError" class="chapter-load-notice" role="alert"><span>{{ chapterLoadError }}</span><button type="button" @click="retryCurrentChapter">重试</button></div>
            <div class="excel-sheet">
              <div class="excel-column-header"><span class="corner-cell"></span><button v-for="column in excelColumns" :key="column" type="button" :class="{ selected: column === excelSelectedColumn }" @click="excelSelectedColumn = column">{{ column }}</button></div>
              <div class="excel-grid" role="grid" aria-label="Excel 阅读工作表" :style="excelGridStyle">
                <div v-for="row in excelVisibleRows" :key="row.index" class="excel-row" role="row" :aria-rowindex="row.index + 1" :style="{ top: `${row.index * excelRowHeight}px`, height: `${excelRowHeight}px` }">
                  <button type="button" class="excel-row-number" :class="{ selected: row.index === excelSelectedRow }" :style="{ height: String(excelRowHeight) + 'px', minHeight: String(excelRowHeight) + 'px' }" :aria-label="'第 ' + (row.index + 1) + ' 行'" @click="selectExcelRow(row.index)">{{ row.index + 1 }}</button>
                  <button v-for="column in excelColumns" :key="column" type="button" class="excel-cell" :class="{ selected: row.index === excelSelectedRow && column === excelSelectedColumn, 'has-text': column === 'A' && Boolean(row.text), 'location-match': highlighted >= 0 && row.index === highlighted + 1 && column === 'A', 'excel-title-cell': row.index === 0 && column === 'A' }" :style="excelCellStyle" :aria-label="column + (row.index + 1)" @click="selectExcelCell(row.index, column)">
                    <span v-if="column === 'A' && row.text" class="excel-cell-text" :data-piece="row.index - 1">{{ row.text }}</span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
        <div v-else class="word-shell">
          <div ref="readerScroll" class="word-workspace" @scroll="onReaderScroll" @mouseup="captureTextSelection"><div v-if="chapterLoading || chapterLoadError" class="chapter-load-notice" :class="{ 'chapter-load-error': chapterLoadError }" role="status"><span v-if="chapterLoading" class="excel-spinner" aria-hidden="true"></span><span>{{ chapterLoadError || '正在读取章节…' }}</span><button v-if="chapterLoadError" type="button" @click="retryCurrentChapter">重试</button></div><div v-else class="word-page"><article class="reading-content" :class="`font-${settings.fontScale}`"><p class="chapter-kicker">{{ selectedBook.title }} / {{ String(selectedChapterIndex + 1).padStart(2, '0') }}</p><h1>{{ currentChapter?.title }}</h1><div class="rule"></div><div class="word-virtual-spacer" :style="{ height: wordTopSpacer + 'px' }"></div><p v-for="paragraph in wordVisibleParagraphs" :key="paragraph.index" :data-piece="paragraph.index" :class="{ 'location-match': paragraph.index === highlighted }">{{ paragraph.text }}</p><div class="word-virtual-spacer" :style="{ height: wordBottomSpacer + 'px' }"></div><footer class="chapter-end"><span>— 本章结束 —</span></footer></article></div></div>
        </div>
        </div>
        <ReaderNavigation :title="currentChapter?.title ?? ''" :index="selectedChapterIndex" :total="selectedBook.chapters.length"
          :percent="currentBookPercent" :busy="chapterLoading || excelLoading || !!chapterLoadError" @move="moveChapter" @finish="goToLibrary(true)" />
      </section>

      <ReaderPreferences v-if="view === 'settings'" v-model="settings" :shortcuts="shortcuts" :save-shortcut="saveShortcut" @backup="createBackup" @restore="triggerRestore" @reset-shortcuts="restoreShortcutDefaults" />
      <section v-if="view === 'about'" class="page settings-page version-page"><div class="page-heading compact"><div><h1>软件更新</h1><p class="heading-copy">查看当前版本，并检查是否有可用更新。</p></div></div><div class="version-summary"><div class="version-mark">OR</div><div><h2>Office Reader</h2><p>当前版本 <strong>v{{ version }}</strong></p></div></div><UpdateSettings v-model:proxy-mode="settings.updateProxyMode" v-model:proxy-url="settings.updateProxy" :before-install="saveCurrentProgress" /></section>
      <AnnotationPanel v-if="annotationOpen && annotationBook" :book="annotationBook" :favorite="annotationFavorite" :tags="annotationTags" :notes="annotationNotes" :current-chapter-id="view === 'reader' && annotationBook.id === selectedBook?.id ? currentChapter?.id : null" :current-chapter-title="view === 'reader' && annotationBook.id === selectedBook?.id ? currentChapter?.title : undefined" :initial-note="annotationInitialNote" :initial-anchor="annotationInitialAnchor" @close="closeAnnotations" @toggle-favorite="toggleAnnotationFavorite" :save-tags="saveAnnotationTags" :save-note="saveAnnotationNote" @locate-note="locateNote" @delete-note="deleteAnnotationNote" @rename-book="renameBook(annotationBook)" />
      <div v-if="toast" class="toast" role="status" aria-live="polite"><AppIcon name="check" size="16" />{{ toast }}</div>
    </main>
  </div>
</template>
