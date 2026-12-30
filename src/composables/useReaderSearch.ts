import { nextTick, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import type { Book } from '../data/reader'
import { invokeCommand, isTauriRuntime } from '../data/tauri'
import type { RuntimeSearchResult } from '../data/tauri'

export type ReaderSearchResult = {
  chapterIndex: number
  chapterTitle: string
  excerpt: string
  matchOffset: number
}

type ReaderSearchOptions = {
  selectedBook: { readonly value: Book | null }
  readerScroll: Ref<HTMLElement | null>
  readerSearchInput: Ref<HTMLInputElement | null>
  ensureChapterContent: (book: Book, chapter: Book['chapters'][number]) => Promise<void>
  selectChapter: (index: number) => void
  locateResult?: (result: ReaderSearchResult, book: Book, chapter: Book['chapters'][number]) => void
}

export function useReaderSearch(options: ReaderSearchOptions) {
  const query = ref('')
  const results = ref<ReaderSearchResult[]>([])
  const open = ref(false)
  const loading = ref(false)
  const error = ref('')
  let version = 0

  function toggle() {
    if (!options.selectedBook.value) return
    if (open.value) {
      close()
      return
    }
    open.value = true
    nextTick(() => options.readerSearchInput.value?.focus())
  }

  function close() {
    version += 1
    loading.value = false
    open.value = false
    query.value = ''
    results.value = []
    error.value = ''
  }

  async function search() {
    const book = options.selectedBook.value
    const needle = query.value.trim().toLocaleLowerCase()
    const currentVersion = ++version
    error.value = ''
    results.value = []
    if (!book || !needle) {
      loading.value = false
      return
    }
    loading.value = true
    try {
      let matches: RuntimeSearchResult[] = []
      if (isTauriRuntime()) {
        matches = await invokeCommand<RuntimeSearchResult[]>('search_library', {
          query: query.value.trim(),
          bookId: book.id,
          limit: 80,
        }) ?? []
        await Promise.all(matches.map((match) => {
          const chapter = book.chapters.find((entry) => entry.id === match.chapter_id)
          return chapter ? options.ensureChapterContent(book, chapter) : Promise.resolve()
        }))
      }
      if (currentVersion !== version) return
      const nextResults: ReaderSearchResult[] = []
      if (isTauriRuntime()) {
        for (const match of matches) {
          const chapterIndex = book.chapters.findIndex((chapter) => chapter.id === match.chapter_id)
          if (chapterIndex < 0) continue
          const chapter = book.chapters[chapterIndex]
          const source = chapter.title + '\n' + chapter.content
          const matchOffset = source.toLocaleLowerCase().indexOf(needle)
          const excerptStart = Math.max(0, matchOffset - 34)
          const excerptEnd = Math.min(source.length, Math.max(matchOffset, 0) + needle.length + 76)
          const prefix = excerptStart > 0 ? '…' : ''
          const suffix = excerptEnd < source.length ? '…' : ''
          nextResults.push({
            chapterIndex,
            chapterTitle: chapter.title,
            excerpt: matchOffset >= 0
              ? prefix + source.slice(excerptStart, excerptEnd).replace(/\s+/g, ' ').trim() + suffix
              : match.excerpt,
            matchOffset: Math.max(0, matchOffset),
          })
        }
      } else {
        for (let chapterIndex = 0; chapterIndex < book.chapters.length; chapterIndex += 1) {
          const chapter = book.chapters[chapterIndex]
          if (currentVersion !== version) return
          await options.ensureChapterContent(book, chapter)
          if (currentVersion !== version) return
          const source = chapter.title + '\n' + chapter.content
          const sourceLower = source.toLocaleLowerCase()
          let searchOffset = 0
          let matchOffset = sourceLower.indexOf(needle, searchOffset)
          while (matchOffset >= 0 && nextResults.length < 80) {
            const excerptStart = Math.max(0, matchOffset - 34)
            const excerptEnd = Math.min(source.length, matchOffset + needle.length + 76)
            const prefix = excerptStart > 0 ? '…' : ''
            const suffix = excerptEnd < source.length ? '…' : ''
            nextResults.push({ chapterIndex, chapterTitle: chapter.title, excerpt: prefix + source.slice(excerptStart, excerptEnd).replace(/\s+/g, ' ').trim() + suffix, matchOffset })
            searchOffset = matchOffset + Math.max(needle.length, 1)
            matchOffset = sourceLower.indexOf(needle, searchOffset)
          }
          if (nextResults.length >= 80) break
        }
      }
      if (currentVersion !== version) return
      results.value = nextResults
      if (!nextResults.length) error.value = '没有找到匹配内容'
    } catch (reason) {
      if (currentVersion === version) error.value = reason instanceof Error ? reason.message : '检索失败，请重试'
    } finally {
      if (currentVersion === version) loading.value = false
    }
  }

  function jump(result: ReaderSearchResult) {
    const book = options.selectedBook.value
    if (!book) return
    options.selectChapter(result.chapterIndex)
    close()
    nextTick(() => {
      const chapter = book.chapters[result.chapterIndex]
      if (chapter && options.locateResult) {
        options.locateResult(result, book, chapter)
        return
      }
      const scroll = options.readerScroll.value
      if (!scroll) return
      if (!chapter) return
      const ratio = result.matchOffset / Math.max(1, chapter.title.length + chapter.content.length)
      scroll.scrollTop = Math.min(scroll.scrollHeight, Math.max(0, scroll.scrollHeight * ratio))
    })
  }

  watch(options.selectedBook, close, { flush: 'sync' })
  watch(query, () => { version += 1; results.value = []; error.value = ''; loading.value = false }, { flush: 'sync' })
  onBeforeUnmount(() => { version += 1 })

  return { query, results, open, loading, error, toggle, close, search, jump }
}
