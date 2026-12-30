import { computed, nextTick, onBeforeUnmount, shallowRef, watch, type Ref } from 'vue'
import { loadChapterContent, type Book } from '../data/reader'
import { invokeCommand, isTauriRuntime, type RuntimeSearchResult } from '../data/tauri'

type LibrarySearchOptions = {
  query: Ref<string>
  books: Readonly<Ref<Book[]>>
  filtered: Readonly<Ref<boolean>>
  openBook: (book: Book) => Promise<void>
  showToast: (message: string) => void
  readerScroll: Ref<HTMLElement | null>
  syncExcelViewport: () => void
  selectedChapterIndex: Ref<number>
  ensureChapterContent: (book: Book, chapter: Book['chapters'][number]) => Promise<void>
}

export function useLibrarySearch(options: LibrarySearchOptions) {
  const results = shallowRef<RuntimeSearchResult[]>([])
  const loading = shallowRef(false)
  const error = shallowRef('')
  const active = computed(() => options.query.value.trim().length > 0)
  let version = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  async function search(value: string, request: number) {
    const next: RuntimeSearchResult[] = []
    const current = () => request === version
    try {
      if (isTauriRuntime()) {
        const scopes = options.filtered.value ? options.books.value.map((book) => book.id) : [undefined]
        for (const bookId of scopes) {
          if (!current() || next.length >= 30) break
          const matches = await invokeCommand<RuntimeSearchResult[]>('search_library', { query: value, bookId, limit: 30 - next.length }) ?? []
          next.push(...matches)
        }
      } else {
        const needle = value.toLocaleLowerCase()
        for (const book of options.books.value) {
          if (!current() || next.length >= 30) break
          const bookMatches = (book.title + ' ' + book.author).toLocaleLowerCase().includes(needle)
          for (const chapter of book.chapters) {
            if (!current() || next.length >= 30) break
            // Library searches stay local; they must not download online chapters.
            if (book.sourceType !== 'Source') await options.ensureChapterContent(book, chapter)
            else if (!chapter.content && book.contentStorage === 'indexeddb') chapter.content = await loadChapterContent(book.id, chapter.id) ?? ''
            if (!current()) return
            const source = chapter.title + '\n' + chapter.content
            const offset = source.toLocaleLowerCase().indexOf(needle)
            if (!bookMatches && offset < 0) continue
            const start = Math.max(0, offset - 40)
            const end = Math.min(source.length, Math.max(0, offset) + needle.length + 100)
            next.push({
              book_id: book.id, book_title: book.title, chapter_id: chapter.id,
              chapter_index: chapter.index, chapter_title: chapter.title,
              excerpt: (start ? '…' : '') + source.slice(start, end).replace(/\s+/g, ' ').trim() + (end < source.length ? '…' : ''),
            })
          }
        }
      }
      if (current()) results.value = next
    } catch (reason) {
      if (current()) error.value = reason instanceof Error ? reason.message : '全文搜索失败，请重新输入关键词重试'
    } finally {
      if (current()) loading.value = false
    }
  }

  async function openResult(result: RuntimeSearchResult) {
    const book = options.books.value.find((entry) => entry.id === result.book_id)
    if (!book) { options.showToast('搜索结果对应的书籍已不在书库中'); return }
    try {
      await options.openBook(book)
      options.selectedChapterIndex.value = Math.max(0, Math.min(result.chapter_index, book.chapters.length - 1))
      await nextTick()
      options.readerScroll.value?.scrollTo({ top: 0 })
      options.syncExcelViewport()
    } catch (reason) {
      options.showToast(reason instanceof Error ? reason.message : '无法打开搜索结果，请重试')
    }
  }

  watch([options.query, () => options.books.value.map((book) => book.id).join('\u0000'), options.filtered], () => {
    if (timer) clearTimeout(timer)
    const request = ++version
    results.value = []
    error.value = ''
    const value = options.query.value.trim()
    loading.value = Boolean(value)
    if (value) timer = setTimeout(() => { void search(value, request) }, 180)
  }, { flush: 'sync' })

  onBeforeUnmount(() => { if (timer) clearTimeout(timer); version += 1 })
  return { results, loading, error, active, openResult }
}
