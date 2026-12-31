import { loadChapterContent, saveBookContent, type Book } from './reader'
import { invokeCommand, type RuntimeChapter } from './tauri'

export async function readChapter(book: Book, chapter: Book['chapters'][number], onStorageChanged: () => void) {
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
    await saveBookContent({ id: book.id, chapters: [chapter] })
    book.contentStorage = 'indexeddb'
    onStorageChanged()
    return
  }
  if (book.contentStorage === 'indexeddb') {
    const content = await loadChapterContent(book.id, chapter.id)
    if (content === undefined) throw new Error('本地章节内容不存在，请重新导入 TXT')
    chapter.content = content
  }
}
