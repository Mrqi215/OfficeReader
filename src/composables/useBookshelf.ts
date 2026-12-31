import { computed, shallowRef, watch, type Ref } from 'vue'
import type { Book, ReadingPosition } from '../data/reader'
import type { useAnnotations } from './useAnnotations'

export type ReadingState = 'unread' | 'reading' | 'finished'
export type SortOrder = 'recent' | 'title' | 'added' | 'progress'

export function useBookshelf(books: Ref<Book[]>, progress: Ref<ReadingPosition[]>, annotations: ReturnType<typeof useAnnotations>) {
  const query = shallowRef('')
  const favoriteOnly = shallowRef(false)
  const tagFilter = shallowRef('')
  const stateFilter = shallowRef<ReadingState | 'all'>('all')
  const savedSort = localStorage.getItem('office-reader.sort')
  const sortBy = shallowRef<SortOrder>(savedSort === 'title' || savedSort === 'added' || savedSort === 'progress' ? savedSort : 'recent')
  const libraryView = shallowRef<'grid' | 'list'>(localStorage.getItem('office-reader.view') === 'list' ? 'list' : 'grid')
  const compactSidebar = shallowRef(localStorage.getItem('office-reader.sidebar') === 'collapsed')
  watch(sortBy, value => localStorage.setItem('office-reader.sort', value))
  watch(libraryView, value => localStorage.setItem('office-reader.view', value))
  watch(compactSidebar, value => localStorage.setItem('office-reader.sidebar', value ? 'collapsed' : 'expanded'))

  const latest = computed(() => {
    const byBook = new Map<string, ReadingPosition>()
    for (const entry of progress.value) {
      const previous = byBook.get(entry.bookId)
      if (!previous || entry.updatedAt >= previous.updatedAt) byBook.set(entry.bookId, entry)
    }
    return byBook
  })
  function stateFor(book: Book): ReadingState {
    if (book.currentPercent >= 100) return 'finished'
    return book.currentPercent > 0 || latest.value.has(book.id) ? 'reading' : 'unread'
  }
  function chapterFor(book: Book) {
    const saved = latest.value.get(book.id)
    if (saved) return Math.max(0, book.chapters.findIndex(chapter => chapter.id === saved.chapterId))
    return Math.max(0, Math.min(book.chapters.length - 1, Math.floor(book.currentPercent * book.chapters.length / 100)))
  }
  function recent(book: Book) {
    return latest.value.get(book.id)?.updatedAt ?? book.lastOpenedAt
  }
  const resumeBook = computed(() => {
    let candidate: Book | undefined
    let lastRead: Book | undefined
    for (const book of books.value) {
      if (stateFor(book) === 'unread' || !book.chapters.length) continue
      if (!candidate || recent(book) > recent(candidate)) candidate = book
      if (latest.value.has(book.id) && (!lastRead || recent(book) > recent(lastRead))) lastRead = book
    }
    return lastRead ?? candidate
  })
  const availableTags = computed(() => [...new Set(Object.values(annotations.tagsByBook.value).flat())].sort((a, b) => a.localeCompare(b, 'zh-CN')))
  watch(availableTags, tags => { if (!tags.includes(tagFilter.value)) tagFilter.value = '' })
  const filtersActive = computed(() => favoriteOnly.value || !!tagFilter.value || stateFilter.value !== 'all')
  const scopedBooks = computed(() => books.value.filter(book =>
    (stateFilter.value === 'all' || stateFor(book) === stateFilter.value) &&
    (!favoriteOnly.value || annotations.isFavorite(book.id)) &&
    (!tagFilter.value || annotations.tagsFor(book.id).includes(tagFilter.value))))
  const filteredBooks = computed(() => {
    const needle = query.value.trim().toLocaleLowerCase()
    const result = scopedBooks.value.filter(book => !needle || `${book.title} ${book.author}`.toLocaleLowerCase().includes(needle))
    return result.sort((a, b) => {
      switch (sortBy.value) {
        case 'title': return a.title.localeCompare(b.title, 'zh-CN')
        case 'added': return b.createdAt.localeCompare(a.createdAt)
        case 'progress': return b.currentPercent - a.currentPercent
        default: return recent(b).localeCompare(recent(a))
      }
    })
  })
  function resetFilters() {
    favoriteOnly.value = false
    tagFilter.value = ''
    stateFilter.value = 'all'
  }
  return { query, favoriteOnly, tagFilter, stateFilter, sortBy, libraryView, compactSidebar, stateFor, chapterFor,
    resumeBook, availableTags, filtersActive, scopedBooks, filteredBooks, resetFilters }
}
