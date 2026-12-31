import { ref, type Ref } from 'vue'
import {
  Book,
  ReaderSettings,
  ReadingPosition,
  loadChapterContent,
  makeBook,
  now,
  saveSettings,
  saveBookContent,
  saveBooks,
  saveProgress,
} from '../data/reader'
import { invokeCommand, isTauriRuntime } from '../data/tauri'
import type { RuntimeBook } from '../data/tauri'

type ImportEvent = { import_id: string; progress: number; message: string }
type ShortcutDefinition = { action: string; shortcut: string; enabled: boolean }
type PendingImport = { sourcePath: string; fileName: string }

type ImporterOptions = {
  books: Ref<Book[]>
  progress: Ref<ReadingPosition[]>
  settings: Ref<ReaderSettings>
  shortcuts: Ref<ShortcutDefinition[]>
  importInput: Ref<HTMLInputElement | null>
  backupInput: Ref<HTMLInputElement | null>
  openBook: (book: Book) => Promise<void>
  hydrateDesktopLibrary: () => Promise<void>
  afterRestore?: () => Promise<void>
  withActionLoading: <T>(label: string, action: () => Promise<T>) => Promise<T>
  showToast: (message: string) => void
}

export function useImporter(options: ImporterOptions) {
  const importing = ref(false)
  const importProgress = ref(0)
  const importMessage = ref('准备导入')
  const activeImportId = ref('')
  const encodingDialogOpen = ref(false)
  const importEncoding = ref('gb18030')
  const pendingImport = ref<PendingImport | null>(null)

  function fileNameFromPath(sourcePath: string) {
    return sourcePath.split(/[\\/]/).pop() || '未命名书籍.txt'
  }

  async function importDesktopFile(sourcePath: string, fileName: string, encoding = 'utf-8') {
    try {
      const title = fileName.replace(/\.[^.]+$/, '')
      const duplicates = await invokeCommand<{ book: RuntimeBook; reasons: string[] }[]>('find_duplicate_books', { sourcePath, title, author: null }) ?? []
      let duplicateAction: 'update' | 'new' | 'cancel' | undefined
      if (duplicates.length) {
        const first = duplicates[0]
        const update = window.confirm('检测到可能重复的书籍：' + first.book.title + '\n原因：' + first.reasons.join('、') + '\n\n点击“确定”更新原书，点击“取消”后再选择是否作为新书导入。')
        if (update) duplicateAction = 'update'
        else if (window.confirm('是否仍然作为新书导入？')) duplicateAction = 'new'
        else duplicateAction = 'cancel'
      }
      const importId = 'import-' + Date.now()
      activeImportId.value = importId
      importing.value = true
      importProgress.value = 0
      importMessage.value = '准备导入'
      const imported = await invokeCommand<{ book: RuntimeBook; chapter_count: number }>('import_book', { sourcePath, importId, duplicateAction, encoding })
      if (!imported) return
      await options.hydrateDesktopLibrary()
      const importedBook = options.books.value.find((book) => book.id === imported.book.id)
      if (importedBook) await options.openBook(importedBook)
      pendingImport.value = null
      encodingDialogOpen.value = false
      options.showToast('已从本机导入文档')
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error)
      if (encoding === 'utf-8' && message.includes('文件编码无法识别')) {
        pendingImport.value = { sourcePath, fileName }
        importEncoding.value = 'gb18030'
        encodingDialogOpen.value = true
        options.showToast('无法按 UTF-8 读取，请选择文件编码后重试')
        return
      }
      throw error
    } finally {
      importing.value = false
      activeImportId.value = ''
    }
  }

  async function confirmImportEncoding() {
    const pending = pendingImport.value
    if (!pending) {
      encodingDialogOpen.value = false
      return
    }
    encodingDialogOpen.value = false
    try {
      await importDesktopFile(pending.sourcePath, pending.fileName, importEncoding.value)
    } catch (error) {
      options.showToast('导入失败：' + (error instanceof Error ? error.message : '请检查编码设置'))
    }
  }

  function cancelImportEncoding() {
    encodingDialogOpen.value = false
    pendingImport.value = null
  }

  async function triggerImport() {
    if (!isTauriRuntime()) {
      options.importInput.value?.click()
      return
    }
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({ title: '选择小说文档', multiple: false, filters: [{ name: '小说文档', extensions: ['txt', 'md', 'markdown', 'html', 'htm', 'epub', 'docx', 'xlsx'] }] })
      if (typeof selected === 'string') await importDesktopFile(selected, fileNameFromPath(selected))
    } catch (error) {
      options.showToast(error instanceof Error ? '选择文件失败：' + error.message : '选择文件失败')
    }
  }

  async function cancelImport() {
    if (!activeImportId.value) return
    try {
      await invokeCommand('cancel_import', { importId: activeImportId.value })
      importMessage.value = '正在取消…'
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '取消导入失败')
    }
  }

  async function exportOffice(book: Book, format: 'docx' | 'xlsx') {
    if (!isTauriRuntime() || book.contentStorage !== 'tauri') {
      options.showToast('DOCX/XLSX 导出需要桌面版书库中的书籍')
      return
    }
    try {
      const { save } = await import('@tauri-apps/plugin-dialog')
      const destination = await save({
        title: '导出 ' + format.toUpperCase(),
        defaultPath: book.title + '.' + format,
        filters: [{ name: format === 'docx' ? 'Word 文档' : 'Excel 工作簿', extensions: [format] }],
      })
      if (!destination) return
      await invokeCommand('export_book_office', { bookId: book.id, format, destinationPath: destination })
      options.showToast('已导出 ' + format.toUpperCase() + ' 文件')
    } catch (error) {
      options.showToast(error instanceof Error ? '导出失败：' + error.message : '导出失败，请稍后重试')
    }
  }

  function downloadTextFile(name: string, content: string, type = 'application/json;charset=utf-8') {
    const blob = new Blob([content], { type })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = name
    anchor.click()
    URL.revokeObjectURL(url)
  }

  async function createBackup() {
    try {
      if (isTauriRuntime()) {
        const { save } = await import('@tauri-apps/plugin-dialog')
        const destination = await save({
          title: '导出 Office Reader 备份',
          defaultPath: 'office-reader-backup-' + new Date().toISOString().slice(0, 10) + '.json',
          filters: [{ name: 'JSON 备份', extensions: ['json'] }],
        })
        if (!destination) return
        await invokeCommand('create_backup_file', { destinationPath: destination })
      } else {
        const readLocal = (key: string, fallback: unknown) => {
          try { return JSON.parse(localStorage.getItem(key) ?? '') ?? fallback } catch { return fallback }
        }
        const booksForBackup = await Promise.all(options.books.value.map(async (book) => {
          const chapters = await Promise.all(book.chapters.map(async (chapter) => ({
            ...chapter,
            content: chapter.content || (book.contentStorage === 'indexeddb' ? await loadChapterContent(book.id, chapter.id) : '') || '',
          })))
          return { ...book, chapters, contentStorage: undefined }
        }))
        const snapshot = JSON.stringify({ version: 1, exported_at: now(), books: booksForBackup, chapters: booksForBackup.flatMap((book) => book.chapters), reading_positions: options.progress.value, settings: options.settings.value, shortcuts: options.shortcuts.value, favorites: readLocal('office-reader.favorites.v1', []), tags: readLocal('office-reader.tags.v1', {}), notes: readLocal('office-reader.notes.v1', {}) }, null, 2)
        downloadTextFile('office-reader-backup-' + new Date().toISOString().slice(0, 10) + '.json', snapshot)
      }
      options.showToast('备份文件已生成')
    } catch (error) {
      options.showToast(error instanceof Error ? '备份失败：' + error.message : '备份失败，请稍后重试')
    }
  }

  async function restoreShortcutDefaults() {
    if (!isTauriRuntime()) { options.showToast('快捷键设置需要桌面版运行时'); return }
    try {
      const shortcuts = await invokeCommand<ShortcutDefinition[]>('restore_default_shortcuts')
      if (shortcuts) options.shortcuts.value = shortcuts
      options.showToast(shortcuts ? '快捷键已恢复默认值' : '快捷键恢复失败')
    } catch (error) {
      options.showToast(error instanceof Error ? '恢复快捷键失败：' + error.message : '恢复快捷键失败')
    }
  }

  async function restoreBackupPath(sourcePath: string) {
    if (!window.confirm('恢复备份会替换当前书库、阅读进度和设置，是否继续？')) return
    await invokeCommand('restore_backup_file', { sourcePath })
    await options.hydrateDesktopLibrary()
    options.showToast('备份已恢复')
  }

  async function triggerRestore() {
    if (!isTauriRuntime()) { options.backupInput.value?.click(); return }
    try {
      const { open } = await import('@tauri-apps/plugin-dialog')
      const selected = await open({ title: '选择 Office Reader 备份', multiple: false, filters: [{ name: 'JSON 备份', extensions: ['json'] }] })
      if (typeof selected === 'string') await restoreBackupPath(selected)
    } catch (error) {
      options.showToast(error instanceof Error ? '恢复失败：' + error.message : '恢复失败，请检查备份文件')
    }
  }

  async function onBackupFileChange(event: Event) {
    const input = event.target as HTMLInputElement
    const file = input.files?.[0]
    if (!file) return
    try {
      const content = await file.text()
      if (!window.confirm('恢复备份会替换当前书库、阅读进度和设置，是否继续？')) return
      if (isTauriRuntime()) {
        await invokeCommand('restore_backup', { backupJson: content })
        await options.hydrateDesktopLibrary()
      } else {
        await restoreBrowserBackup(content)
        await options.afterRestore?.()
      }
      options.showToast('备份已恢复')
    } catch (error) {
      options.showToast(error instanceof Error ? '恢复失败：' + error.message : '恢复失败，请检查备份文件')
    } finally {
      input.value = ''
    }
  }

  async function restoreBrowserBackup(content: string) {
    const snapshot = JSON.parse(content) as {
      version?: number
      books?: Book[]
      chapters?: Book['chapters']
      reading_positions?: ReadingPosition[]
      settings?: Partial<ReaderSettings>
      favorites?: string[]
      tags?: Record<string, string[]>
      notes?: Record<string, unknown[]>
    }
    if (!Array.isArray(snapshot.books) || !Array.isArray(snapshot.reading_positions)) {
      throw new Error('备份文件缺少书库或阅读进度')
    }
    const rawBooks = snapshot.books as unknown as Array<Record<string, unknown>>
    const rawChapterRecords = (Array.isArray(snapshot.chapters) ? snapshot.chapters : []) as unknown as Array<Record<string, unknown>>
    const sourceType = (value: unknown): Book['sourceType'] => {
      const type = String(value ?? 'TXT').toLowerCase()
      if (type === 'markdown') return 'Markdown'
      if (type === 'html') return 'HTML'
      if (type === 'epub') return 'EPUB'
      if (type === 'docx') return 'DOCX'
      if (type === 'xlsx') return 'XLSX'
      if (type === 'demo') return 'Demo'
      if (type === 'source') return 'Source'
      return 'TXT'
    }
    const restoredBooks = rawBooks.map((raw) => {
      const id = String(raw.id ?? '')
      const rawChapters = Array.isArray(raw.chapters)
        ? raw.chapters as Array<Record<string, unknown>>
        : rawChapterRecords.filter((chapter) => String(chapter.bookId ?? chapter.book_id ?? '') === id)
      const chapters = rawChapters.map((chapter, index) => ({
        id: String(chapter.id ?? (id + '-' + index)),
        index: Number(chapter.index ?? chapter.chapter_index ?? index),
        title: String(chapter.title ?? ('第 ' + (index + 1) + ' 章')),
        content: String(chapter.content ?? ''),
        startOffset: Number(chapter.startOffset ?? chapter.start_offset ?? 0),
        endOffset: Number(chapter.endOffset ?? chapter.end_offset ?? 0),
      }))
      return {
        id,
        title: String(raw.title ?? '未命名书籍'),
        author: String(raw.author ?? '未知作者'),
        sourcePath: String(raw.sourcePath ?? raw.source_path ?? ''),
        sourceType: sourceType(raw.sourceType ?? raw.source_type),
        totalChars: Number(raw.totalChars ?? raw.total_chars ?? chapters.reduce((sum, chapter) => sum + chapter.content.length, 0)),
        currentPercent: Number(raw.currentPercent ?? raw.current_percent ?? 0),
        createdAt: String(raw.createdAt ?? raw.created_at ?? now()),
        updatedAt: String(raw.updatedAt ?? raw.updated_at ?? now()),
        lastOpenedAt: String(raw.lastOpenedAt ?? raw.last_opened_at ?? raw.updatedAt ?? raw.updated_at ?? now()),
        chapters,
      } as Book
    })
    for (const book of restoredBooks) {
      if (book.chapters.some((chapter) => chapter.content)) {
        await saveBookContent(book)
        book.contentStorage = 'indexeddb'
        book.chapters.forEach((chapter) => { chapter.content = '' })
      }
    }
    options.books.value = restoredBooks
    const rawPositions = snapshot.reading_positions as unknown as Array<Record<string, unknown>>
    options.progress.value = rawPositions.map((position) => ({
      bookId: String(position.bookId ?? position.book_id ?? ''),
      chapterId: String(position.chapterId ?? position.chapter_id ?? ''),
      paragraphIndex: Number(position.paragraphIndex ?? position.paragraph_index ?? 0),
      charOffset: Number(position.charOffset ?? position.char_offset ?? 0),
      percent: Number(position.percent ?? 0),
      lastReadText: String(position.lastReadText ?? position.last_read_text ?? ''),
      updatedAt: String(position.updatedAt ?? position.updated_at ?? now()),
    }))
    const rawSettings = (snapshot.settings ?? {}) as Record<string, unknown>
    options.settings.value = {
      ...options.settings.value,
      readerMode: (rawSettings.readerMode ?? rawSettings.reader_mode ?? options.settings.value.readerMode) as ReaderSettings['readerMode'],
      colorTheme: (rawSettings.colorTheme ?? rawSettings.color_theme ?? options.settings.value.colorTheme) as ReaderSettings['colorTheme'],
      fontScale: (rawSettings.fontScale ?? rawSettings.font_scale ?? options.settings.value.fontScale) as ReaderSettings['fontScale'],
      wordFontFamily: typeof rawSettings.wordFontFamily === 'string' ? rawSettings.wordFontFamily : options.settings.value.wordFontFamily,
      excelFontFamily: typeof rawSettings.excelFontFamily === 'string' ? rawSettings.excelFontFamily : options.settings.value.excelFontFamily,
      excelFontSize: typeof rawSettings.excelFontSize === 'number' ? Math.max(10, Math.min(24, Math.round(rawSettings.excelFontSize))) : options.settings.value.excelFontSize,
      textBold: Boolean(rawSettings.textBold ?? options.settings.value.textBold),
      textItalic: Boolean(rawSettings.textItalic ?? options.settings.value.textItalic),
      textUnderline: Boolean(rawSettings.textUnderline ?? options.settings.value.textUnderline),
      textAlign: ['left', 'center', 'right', 'justify'].includes(String(rawSettings.textAlign))
        ? rawSettings.textAlign as ReaderSettings['textAlign'] : options.settings.value.textAlign,
      compactMode: Boolean(rawSettings.compactMode ?? rawSettings.compact_mode ?? options.settings.value.compactMode),
      alwaysOnTop: Boolean(rawSettings.alwaysOnTop ?? rawSettings.always_on_top ?? options.settings.value.alwaysOnTop),
      closeToTray: Boolean(rawSettings.closeToTray ?? rawSettings.close_to_tray ?? options.settings.value.closeToTray),
      autoSave: Boolean(rawSettings.autoSave ?? rawSettings.auto_save ?? options.settings.value.autoSave),
    }
    saveBooks(options.books.value)
    saveProgress(options.progress.value)
    saveSettings(options.settings.value)
    if (snapshot.favorites) localStorage.setItem('office-reader.favorites.v1', JSON.stringify(snapshot.favorites))
    if (snapshot.tags) localStorage.setItem('office-reader.tags.v1', JSON.stringify(snapshot.tags))
    if (snapshot.notes) localStorage.setItem('office-reader.notes.v1', JSON.stringify(snapshot.notes))
  }

  async function onFileChange(event: Event) {
    const input = event.target as HTMLInputElement
    const file = input.files?.[0]
    if (!file) return
    try {
      const nativePath = (file as File & { path?: string }).path
      if (nativePath && isTauriRuntime()) {
        await importDesktopFile(nativePath, file.name)
        return
      }
      if (/\.epub$/i.test(file.name)) {
        options.showToast('EPUB 导入需要桌面版运行时')
        return
      }
      if (/\.(docx|xlsx)$/i.test(file.name)) {
        options.showToast('DOCX/XLSX 导入需要桌面版运行时')
        return
      }
      const text = await file.text()
      if (!text.trim()) { options.showToast('文件没有可读取的正文'); return }
      const book = makeBook(text, file.name)
      await saveBookContent(book)
      book.contentStorage = 'indexeddb'
      book.chapters.forEach((chapter) => { chapter.content = '' })
      options.books.value.unshift(book)
      saveBooks(options.books.value)
      options.showToast('已导入《' + book.title + '》，识别 ' + book.chapters.length + ' 个章节')
      await options.openBook(book)
    } catch (error) {
      options.showToast(error instanceof Error ? '导入失败：' + error.message : '导入失败，请确认文件编码和内容')
    } finally {
      input.value = ''
    }
  }

  return { importing, importProgress, importMessage, activeImportId, encodingDialogOpen, importEncoding, triggerImport, cancelImport,
    createBackup: () => options.withActionLoading('生成备份', createBackup),
    restoreShortcutDefaults: () => options.withActionLoading('恢复快捷键', restoreShortcutDefaults),
    triggerRestore: () => options.withActionLoading('恢复备份', triggerRestore),
    exportOffice: (book: Book, format: 'docx' | 'xlsx') => options.withActionLoading('导出文档', () => exportOffice(book, format)),
    onBackupFileChange: (event: Event) => options.withActionLoading('恢复备份', () => onBackupFileChange(event)),
    onFileChange: (event: Event) => options.withActionLoading('导入文档', () => onFileChange(event)),
    confirmImportEncoding, cancelImportEncoding }
}
