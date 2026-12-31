import { loadChapterContent, type Book, type Chapter } from './reader'
import { invokeCommand, type RuntimeChapter } from './tauri'

export async function readChapter(book: Book, chapter: Chapter) {
  if (chapter.content) return
  if (book.contentStorage === 'tauri') {
    const loaded = await invokeCommand<RuntimeChapter>('get_chapter_content', { bookId: book.id, chapterId: chapter.id })
    if (!loaded) throw new Error('章节读取失败，请重试')
    chapter.content = loaded.content
  } else if (book.contentStorage === 'indexeddb') {
    const content = await loadChapterContent(book.id, chapter.id)
    if (content === undefined) throw new Error('本地章节内容不存在，请重新导入 TXT')
    chapter.content = content
  }
}
