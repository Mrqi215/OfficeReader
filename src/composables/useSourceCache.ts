import { onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { cachedChapterIds, deleteBookContent, loadChapterContent, saveBookContent, saveBooks, type Book, type Chapter, type ReaderSettings } from '../data/reader'
import { readChapter } from '../data/readChapter'
import { invokeCommand, isTauriRuntime } from '../data/tauri'

export type CacheAction = 'next50' | 'next100' | 'all' | 'txt' | 'pause' | 'resume' | 'cancel' | 'clear'
export interface CacheStatus {
  count: number
  state: 'idle' | 'queued' | 'running' | 'paused' | 'failed' | 'clearing'
  error?: string
  completed: number
}

interface CacheIndex {
  ids: Set<string>
  unavailable?: boolean
  ready: Promise<void>
  pending: Map<string, Promise<string>>
}

export function useSourceCache(books: Ref<Book[]>, settings: Ref<ReaderSettings>, chapterFor: (book: Book) => number, notify: (message: string) => void) {
  const statuses = ref<Record<string, CacheStatus>>({})
  const indexes = new Map<string, CacheIndex>()
  let prefetchVersion = 0
  let stopped = false
  let working = false

  function attach(book: Book) {
    statuses.value[book.id] = { count: 0, completed: 0, state: book.cachePlan ? 'paused' : 'idle' }
    const index: CacheIndex = { ids: new Set(), ready: Promise.resolve(), pending: new Map() }
    indexes.set(book.id, index)
    index.ready = cachedChapterIds(book.id).then(ids => {
      if (indexes.get(book.id) !== index) return
      index.ids = ids
      const status = statuses.value[book.id]
      status.count = ids.size
      const plan = book.cachePlan
      if (plan) status.completed = book.chapters.slice(plan.start, plan.end).filter(chapter => ids.has(chapter.id)).length
    }).catch(() => {
      if (indexes.get(book.id) === index) {
        index.unavailable = true
        notify('读取缓存目录失败，请检查存储空间')
      }
    })
  }

  watch(() => books.value.filter(book => book.sourceType === 'Source'), online => {
    for (const book of online) if (!indexes.has(book.id)) attach(book)
    for (const id of indexes.keys()) {
      if (!online.some(book => book.id === id)) {
        indexes.delete(id)
        delete statuses.value[id]
      }
    }
  }, { immediate: true, flush: 'sync' })

  // All readers share one in-flight request. Only foreground reading keeps text in Vue.
  async function load(book: Book, chapter: Chapter): Promise<string> {
    const index = indexes.get(book.id)
    if (!index || statuses.value[book.id].state === 'clearing') throw new Error('缓存正在清理')
    await index.ready
    const existing = index.pending.get(chapter.id)
    if (existing) return existing
    const request = (async () => {
      const cached = index.unavailable || index.ids.has(chapter.id) ? await loadChapterContent(book.id, chapter.id) : undefined
      if (cached) return cached
      if (!book.sourceId) throw new Error('在线书籍缺少书源 ID')
      const text = await invokeCommand<string>('source_chapter_content', {
        mode: settings.value.sourceMode, bookId: book.sourceId, chapterId: chapter.id.slice(book.id.length + 1),
      })
      const content = text?.replace(/\r\n?/g, '\n').trim()
      if (!content) throw new Error('在线章节读取失败，请重试')
      if (indexes.get(book.id) !== index || statuses.value[book.id].state === 'clearing') return content
      await saveBookContent({ id: book.id, chapters: [{ ...chapter, content }] })
      if (indexes.get(book.id) === index) {
        const status = statuses.value[book.id]
        const plan = book.cachePlan
        if (!index.ids.has(chapter.id) && plan && chapter.index >= plan.start && chapter.index < plan.end) {
          status.completed++
        }
        index.ids.add(chapter.id)
        status.count = index.ids.size
        if (!book.contentStorage) {
          book.contentStorage = 'indexeddb'
          saveBooks(books.value)
        }
      }
      return content
    })()
    index.pending.set(chapter.id, request)
    try { return await request } finally { index.pending.delete(chapter.id) }
  }

  async function ensureChapterContent(book: Book, chapter: Chapter) {
    if (book.sourceType !== 'Source') return readChapter(book, chapter)
    if (!chapter.content) chapter.content = await load(book, chapter)
  }

  function stopPrefetch() { ++prefetchVersion }
  async function preload(book: Book, current: number) {
    const version = ++prefetchVersion
    const index = indexes.get(book.id)
    if (!index || !isTauriRuntime()) return
    await index.ready
    for (const chapter of book.chapters.slice(current + 1, current + 6)) {
      if (version !== prefetchVersion || !settings.value.preloadChapters || indexes.get(book.id) !== index) break
      if (index.ids.has(chapter.id)) continue
      try { await load(book, chapter) } catch { break } // Reading a cached chapter must also work offline.
    }
  }

  function exportText(book: Book, parts: string[]) {
    const url = URL.createObjectURL(new Blob(parts, { type: 'text/plain;charset=utf-8' }))
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = book.title + '.txt'
    anchor.click()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
  }

  async function run(book: Book) {
    const plan = book.cachePlan!
    const status = statuses.value[book.id]
    const index = indexes.get(book.id)!
    status.state = 'running'
    status.error = undefined
    const active = () => !stopped && status.state === 'running' && book.cachePlan === plan && indexes.get(book.id) === index
    try {
      await index.ready
      const parts: string[] = []
      for (const chapter of book.chapters.slice(plan.start, plan.end)) {
        if (!active()) return
        if (!plan.txt && index.ids.has(chapter.id)) continue
        const content = await load(book, chapter)
        if (plan.txt) parts.push(chapter.title + '\n\n' + content + '\n\n')
      }
      if (!active()) return
      saveBooks(books.value.map(item => item === book ? { ...book, cachePlan: undefined } : item))
      if (plan.txt) exportText(book, parts)
      delete book.cachePlan
      status.state = 'idle'
      notify('《' + book.title + '》' + (plan.txt ? '已生成 TXT' : '已缓存'))
    } catch (error) {
      if (!active()) return
      status.state = 'failed'
      status.error = error instanceof Error ? error.message : String(error)
      notify('《' + book.title + '》下载中断，可从书库继续')
    }
  }

  async function pump() {
    if (working) return
    working = true
    try {
      while (!stopped) {
        const next = books.value.find(book => statuses.value[book.id]?.state === 'queued')
        if (!next) break
        await run(next)
      }
    } finally { working = false }
  }

  async function clear(book: Book) {
    const status = statuses.value[book.id]
    status.state = 'clearing'
    delete book.cachePlan
    try {
      await deleteBookContent(book.id)
      for (const chapter of book.chapters) chapter.content = ''
      if (books.value.includes(book)) attach(book)
    } finally {
      status.state = 'idle'
    }
  }

  async function action(book: Book, kind: CacheAction) {
    const status = statuses.value[book.id]
    if (!status || status.state === 'clearing') return
    try {
      if (kind === 'pause') { status.state = 'paused'; return }
      if (kind === 'clear') {
        if (!window.confirm('清除《' + book.title + '》的离线章节？目录和阅读进度会保留。')) return
        await clear(book)
      } else if (kind === 'cancel') {
        delete book.cachePlan
        status.state = 'idle'
      } else {
        if (kind !== 'resume') {
          const range = kind === 'next50' || kind === 'next100'
          const start = range ? chapterFor(book) + 1 : 0
          const end = range ? Math.min(start + (kind === 'next50' ? 50 : 100), book.chapters.length) : book.chapters.length
          if (end <= start) { notify('已是最后一章'); return }
          const ids = indexes.get(book.id)!.ids
          status.completed = book.chapters.slice(start, end).filter(chapter => ids.has(chapter.id)).length
          book.cachePlan = { start, end, txt: kind === 'txt' }
        }
        if (!book.cachePlan) return
        status.state = 'queued'
      }
      saveBooks(books.value)
      void pump()
    } catch (error) {
      if (status.state === 'queued') status.state = 'paused'
      notify(error instanceof Error ? error.message : '无法更新缓存，请检查存储空间')
    }
  }
  onBeforeUnmount(() => { stopped = true; stopPrefetch() })
  return { statuses, ensureChapterContent, preload, stopPrefetch, action, clear }
}
