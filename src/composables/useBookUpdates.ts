import { computed, onBeforeUnmount, shallowRef, watch, type Ref } from 'vue'
import { saveBooks, type Book, type Chapter, type ReaderSettings } from '../data/reader'
import { invokeCommand, isTauriRuntime, type SourceChapter } from '../data/tauri'

const interval = 6 * 60 * 60 * 1000

export function sourceDirectory(bookId: string, rows: SourceChapter[]): Chapter[] {
  const ids = new Set<string>()
  if (!rows.length) throw new Error('书源没有返回目录')
  return rows.map((row, index) => {
    if (!row.id || ids.has(row.id)) throw new Error('目录中存在空白或重复章节 ID')
    ids.add(row.id)
    return { id: bookId + '-' + row.id, title: row.title, index, content: '', startOffset: 0, endOffset: Number(row.words ?? 0) }
  })
}

// Only accept append-only updates. A partial or reordered response must never
// displace an existing chapter, cached body, note, or reading location.
function appendDirectory(book: Book, rows: SourceChapter[]) {
  const next = sourceDirectory(book.id, rows)
  const oldLength = book.chapters.length
  if (book.chapters.some((chapter, i) => next[i]?.id !== chapter.id)) throw new Error('目录顺序变化，已保留本地目录')
  const added = next.length - oldLength
  if (!added) return { ...book, checkedAt: Date.now() }
  return {
    ...book,
    checkedAt: Date.now(),
    newChapters: (book.newChapters ?? 0) + added,
    currentPercent: Math.min(99, Math.round(book.currentPercent * oldLength / next.length)),
    chapters: book.chapters.concat(next.slice(oldLength)),
  }
}

export function useBookUpdates(books: Ref<Book[]>, settings: Ref<ReaderSettings>) {
  const online = computed(() => books.value.filter(book => book.sourceType === 'Source' && book.sourceId))
  const checking = shallowRef(false)
  const report = shallowRef('')
  const failure = shallowRef('')
  let timer: ReturnType<typeof setTimeout> | undefined
  let stopped = false
  const failedAt = new WeakMap<Book, number>()
  const dueAt = (book: Book) => Math.max(failedAt.get(book) ?? 0, book.checkedAt ?? 0) + interval

  function schedule() {
    clearTimeout(timer)
    if (stopped || !settings.value.checkBookUpdates || !online.value.length || !isTauriRuntime()) return
    const next = Math.min(...online.value.map(dueAt))
    timer = setTimeout(() => { void check(false) }, Math.max(1500, Math.min(interval, next - Date.now())))
  }

  async function check(manual = true) {
    if (checking.value || !isTauriRuntime()) return
    clearTimeout(timer)
    const pending = online.value.filter(book => manual || Date.now() >= dueAt(book))
    checking.value = true
    let added = 0
    let failures = 0
    failure.value = ''
    try {
      for (const book of pending) {
        if (stopped || (!manual && !settings.value.checkBookUpdates)) break
        if (!books.value.includes(book)) continue
        try {
          const rows = await invokeCommand<SourceChapter[]>('source_chapters', { bookId: book.sourceId, mode: settings.value.sourceMode })
          if (stopped || (!manual && !settings.value.checkBookUpdates)) return
          if (!books.value.includes(book)) continue
          const updated = appendDirectory(book, rows ?? [])
          saveBooks(books.value.map(item => item === book ? updated : item))
          added += updated.chapters.length - book.chapters.length
          Object.assign(book, updated)
        } catch (error) {
          failedAt.set(book, Date.now())
          failures++
          failure.value = '《' + book.title + '》' + (error instanceof Error ? error.message : String(error))
        }
      }
      report.value = (added ? '新增 ' + added + ' 章' : failures ? '' : '目录已是最新') +
        (failures ? (added ? ' · ' : '') + failures + ' 本检查失败' : '')
    } finally {
      checking.value = false
      schedule()
    }
  }

  watch([() => settings.value.checkBookUpdates, () => online.value.map(book => book.id).join(',')], () => {
    if (!checking.value) schedule()
  }, { immediate: true })
  onBeforeUnmount(() => { stopped = true; clearTimeout(timer) })
  return { online, checking, report, failure, check }
}
