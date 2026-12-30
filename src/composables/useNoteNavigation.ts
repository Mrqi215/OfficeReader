import { nextTick } from 'vue'
import type { Book } from '../data/reader'
import type { RuntimeNote } from '../data/tauri'

type Options = {
  selectedBook: Readonly<{ value: Book | null }>
  selectChapter: (index: number) => void
  ensureChapterContent: (book: Book, chapter: Book['chapters'][number]) => Promise<void>
  locate: (result: { matchOffset: number }, book: Book, chapter: Book['chapters'][number]) => void
  close: () => void
  showToast: (message: string) => void
}

export function useNoteNavigation(options: Options) {
  async function locateNote(note: RuntimeNote) {
    const book = options.selectedBook.value
    if (!book || !note.chapter_id || note.char_offset == null) return
    const chapterIndex = book.chapters.findIndex((chapter) => chapter.id === note.chapter_id)
    if (chapterIndex < 0) return
    const chapter = book.chapters[chapterIndex]
    options.selectChapter(chapterIndex)
    try {
      await options.ensureChapterContent(book, chapter)
      await nextTick()
      options.locate({ matchOffset: note.char_offset + chapter.title.length + 1 }, book, chapter)
      options.close()
    } catch (error) {
      options.showToast(error instanceof Error ? error.message : '无法定位笔记原文')
    }
  }

  return { locateNote }
}
