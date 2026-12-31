import type { Ref } from 'vue'
import { invokeCommand, type RuntimeBook, type RuntimeChapterSummary, type ShortcutDefinition } from './tauri'
import { saveBooks, saveProgress, type Book, type ReaderMode, type ReaderSettings, type ReadingPosition } from './reader'

export async function loadDesktopLibrary(books: Ref<Book[]>, progress: Ref<ReadingPosition[]>, settings: Ref<ReaderSettings>, shortcuts: Ref<ShortcutDefinition[]>) {
  const storedMode = await invokeCommand<ReaderMode>('get_reader_mode')
  const storedSettings = await invokeCommand<{ reader_mode: ReaderMode; color_theme: 'light' | 'dark'; font_scale: 'small' | 'medium' | 'large'; compact_mode: boolean; always_on_top: boolean; close_to_tray: boolean; auto_save: boolean }>('get_settings')
  if (storedSettings) {
    settings.value.readerMode = storedSettings.reader_mode
    settings.value.colorTheme = storedSettings.color_theme
    settings.value.fontScale = storedSettings.font_scale
    settings.value.compactMode = storedSettings.compact_mode
    settings.value.alwaysOnTop = storedSettings.always_on_top
    settings.value.closeToTray = storedSettings.close_to_tray
    settings.value.autoSave = storedSettings.auto_save
  } else if (storedMode === 'word' || storedMode === 'excel') {
    settings.value.readerMode = storedMode
  }
  shortcuts.value = await invokeCommand<ShortcutDefinition[]>('list_shortcuts') ?? shortcuts.value
  const runtimeBooks = await invokeCommand<RuntimeBook[]>('list_books')
  if (!runtimeBooks?.length) {
    books.value = books.value.filter((book) => book.contentStorage !== 'tauri')
    progress.value = progress.value.filter((entry) => books.value.some((book) => book.id === entry.bookId))
    saveBooks(books.value)
    saveProgress(progress.value)
    return
  }
  const runtimeIds = new Set(runtimeBooks.map((book) => book.id))
  const positions: ReadingPosition[] = []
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
      positions.push(progressEntry)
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
  const localBooks = books.value.filter(book => book.contentStorage !== 'tauri' && !runtimeIds.has(book.id))
  const localIds = new Set(localBooks.map(book => book.id))
  progress.value = [...positions, ...progress.value.filter(entry => localIds.has(entry.bookId))]
  books.value = [...hydrated, ...localBooks]
  saveBooks(books.value)
  saveProgress(progress.value)
}
