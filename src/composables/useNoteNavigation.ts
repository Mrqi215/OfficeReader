import type { Ref } from 'vue'
import type { Book } from '../data/reader'
import type { RuntimeNote } from '../data/tauri'
import type { Destination } from './useReaderLocator'

type Options = {
  annotationBook: Ref<Book | null>
  openBook: (book: Book, destination: Destination) => Promise<void>
  close: () => void
  showToast: (message: string) => void
}

export function useNoteNavigation(options: Options) {
  async function locateNote(note: RuntimeNote) {
    const book = options.annotationBook.value
    if (!book || book.id !== note.book_id || !note.chapter_id) return
    if (!book.chapters.some(chapter => chapter.id === note.chapter_id)) {
      options.showToast('笔记对应的章节已不在书中')
      return
    }
    options.close()
    await options.openBook(book, { chapterId: note.chapter_id, offset: note.char_offset ?? undefined })
  }
  return { locateNote }
}
