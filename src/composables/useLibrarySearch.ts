import { computed, nextTick, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import type { Book } from '../data/reader'
import { invokeCommand, isTauriRuntime } from '../data/tauri'
import type { RuntimeSearchResult } from '../data/tauri'

type LibrarySearchOptions = {
  query: Ref<string>
  books: Ref<Book[]>
  openBook: (book: Book) => Promise<void>
  showToast: (message: string) => void
  readerScroll: Ref<HTMLElement | null>
  syncExcelViewport: () => void
  selectedChapterIndex: Ref<number>
  ensureChapterContent?: (book: Book, chapter: Book['chapters'][number]) => Promise<void>
}

export function useLibrarySearch(options: LibrarySearchOptions) {
  const results = ref<RuntimeSearchResult[]>([])
  const loading = ref(false)
  const active = computed(() => options.query.value.trim().length > 0)
  let version = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  async function search(value: string) {
    const currentVersion = ++version
    if (!value.trim()) {
      results.value = []
      loading.value = false
      return
    }
    loading.value = true
    try {
      let next: RuntimeSearchResult[] = []
      if (isTauriRuntime()) {
        next = await invokeCommand<RuntimeSearchResult[]>('search_library', {
          query: value.trim(),
          limit: 30,
        }) ?? []
      } else {
        const needle = value.trim().toLocaleLowerCase()
        for (const book of options.books.value) {
          const bookMatches = (book.title + ' ' + book.author).toLocaleLowerCase().includes(needle)
          for (let chapterIndex = 0; chapterIndex < book.chapters.length && next.length < 30; chapterIndex += 1) {
            const chapter = book.chapters[chapterIndex]
            if (options.ensureChapterContent) await options.ensureChapterContent(book, chapter)
            const source = chapter.title + '\n' + chapter.content
            const sourceLower = source.toLocaleLowerCase()
            const matchOffset = sourceLower.indexOf(needle)
            if (!bookMatches && matchOffset < 0) continue
            const start = Math.max(0, matchOffset < 0 ? 0 : matchOffset - 40)
            const end = Math.min(source.length, (matchOffset < 0 ? 0 : matchOffset) + needle.length + 100)
            next.push({
              book_id: book.id,
              book_title: book.title,
              chapter_id: chapter.id,
              chapter_index: chapterIndex,
              chapter_title: chapter.title,
              excerpt: (start > 0 ? '…' : '') + source.slice(start, end).replace(/\s+/g, ' ').trim() + (end < source.length ? '…' : ''),
            })
          }
        }
      }
      if (currentVersion === version) results.value = next ?? []
    } catch (error) {
      if (currentVersion === version) {
        results.value = []
        options.showToast(error instanceof Error ? error.message : '全文搜索失败，请重试')
      }
    } finally {
      if (currentVersion === version) loading.value = false
    }
  }

  function openResult(result: RuntimeSearchResult) {
    const book = options.books.value.find((entry) => entry.id === result.book_id)
    if (!book) {
      options.showToast('搜索结果对应的书籍已不在书库中')
      return
    }
    void options.openBook(book).then(() => {
      const chapterIndex = Math.max(0, Math.min(result.chapter_index, book.chapters.length - 1))
      options.selectedChapterIndex.value = chapterIndex
      nextTick(() => {
        options.readerScroll.value?.scrollTo({ top: 0 })
        options.syncExcelViewport()
      })
    })
  }

  const stop = watch(options.query, (value) => {
    if (timer) clearTimeout(timer)
    const next = value.trim()
    if (!next) {
      void search('')
      return
    }
    timer = setTimeout(() => { void search(next) }, 180)
  })

  onBeforeUnmount(() => {
    stop()
    if (timer) clearTimeout(timer)
    version += 1
  })

  return {
    results,
    loading,
    active,
    openResult,
  }
}
