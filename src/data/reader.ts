export type ReaderMode = 'word' | 'excel'
export type ColorTheme = 'light' | 'dark'

export interface Chapter {
  id: string
  index: number
  title: string
  content: string
  startOffset: number
  endOffset: number
}

export interface Book {
  id: string
  title: string
  author: string
  sourcePath: string
  sourceType: 'TXT' | 'Markdown' | 'HTML' | 'EPUB' | 'DOCX' | 'XLSX' | 'Demo' | 'Source'
  sourceId?: string
  sourceName?: string
  newChapters?: number
  checkedAt?: number
  cachePlan?: { start: number; end: number; txt: boolean }
  coverUrl?: string
  totalChars: number
  currentPercent: number
  createdAt: string
  updatedAt: string
  lastOpenedAt: string
  chapters: Chapter[]
  contentStorage?: 'indexeddb' | 'tauri'
}

export interface ReadingPosition {
  bookId: string
  chapterId: string
  paragraphIndex: number
  charOffset: number
  percent: number
  lastReadText: string
  updatedAt: string
}

export interface ReaderSettings {
  readerMode: ReaderMode
  colorTheme: ColorTheme
  fontScale: 'small' | 'medium' | 'large'
  wordFontFamily: string
  textBold: boolean
  textItalic: boolean
  textUnderline: boolean
  textAlign: 'left' | 'center' | 'right' | 'justify'
  excelFontFamily: string
  excelFontSize: number
  compactMode: boolean
  alwaysOnTop: boolean
  autoSave: boolean
  closeToTray: boolean
  sourceMode: 'auto' | 'direct' | 'system'
  preloadChapters: boolean
  checkBookUpdates: boolean
  updateProxyMode: 'auto' | 'manual'
  updateProxy: string
}

const BOOKS_KEY = 'office-reader.books.v1'
const PROGRESS_KEY = 'office-reader.progress.v1'
const SETTINGS_KEY = 'office-reader.settings.v1'
const CONTENT_DB = 'office-reader.content.v1'
const CONTENT_STORE = 'chapters'

interface StoredChapterContent {
  key: string
  bookId: string
  chapterId: string
  content: string
}

let contentDatabasePromise: Promise<IDBDatabase> | undefined

const now = () => new Date().toISOString()

const demoBooks: Book[] = [
  {
    id: 'demo-mountain', title: '山茶文具店', author: '小川糸', sourcePath: '演示书籍 · 本地样本', sourceType: 'Demo', totalChars: 8320, currentPercent: 0, createdAt: '2026-12-24T08:00:00.000Z', updatedAt: '2026-12-24T08:00:00.000Z', lastOpenedAt: '2026-12-24T08:00:00.000Z',
    chapters: [
      { id: 'demo-mountain-1', index: 0, title: '第一章  一封迟到的信', startOffset: 0, endOffset: 3870, content: '清晨的风从山坡上下来，带着湿润的茶香。\n\n我打开店门，把昨日晾在窗边的信纸收好。纸上的字迹并不急，像一个人在很远的地方慢慢说话。\n\n山茶文具店每天九点开门。来这里的人，有的挑一支笔，有的只坐一会儿。他们把想说而没有说出口的话，交给我替他们写下。\n\n今天的第一封信，是写给一位已经离开很久的人。' },
      { id: 'demo-mountain-2', index: 1, title: '第二章  写信的人', startOffset: 3870, endOffset: 8320, content: '午后的光线穿过纸灯笼，在桌面上落下几块安静的影子。\n\n写信的人坐在靠窗的位置。他说自己忘了对母亲说谢谢，也忘了在那天的电话里多停留一分钟。\n\n我为他选了一张浅灰色的信纸，墨水用深蓝。这样的颜色适合说真心话：不张扬，却能在时间里留下清楚的痕迹。\n\n信写完以后，他把信封收进大衣口袋，向我点头。门铃响了一声，风又从山坡上下来。' },
    ],
  },
  {
    id: 'demo-window', title: '窗边的夜航', author: '林照', sourcePath: '演示书籍 · 本地样本', sourceType: 'Demo', totalChars: 5680, currentPercent: 34, createdAt: '2026-12-21T08:00:00.000Z', updatedAt: '2026-12-23T12:00:00.000Z', lastOpenedAt: '2026-12-23T12:00:00.000Z',
    chapters: [
      { id: 'demo-window-1', index: 0, title: '起飞前', startOffset: 0, endOffset: 2880, content: '飞机起飞前，城市像一张还没有折好的地图。\n\n我在窗边等最后一束地面的光。' },
      { id: 'demo-window-2', index: 1, title: '云层之上', startOffset: 2880, endOffset: 5680, content: '云层之上没有街道，也没有人催促时间。\n\n我把书翻到下一页，听见引擎平稳的声音。' },
    ],
  },
]

function readJson<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(key)
    return raw ? JSON.parse(raw) as T : fallback
  } catch {
    return fallback
  }
}

function writeJson(key: string, value: unknown) {
  localStorage.setItem(key, JSON.stringify(value))
}

export function loadBooks(): Book[] {
  const saved = readJson<Book[] | null>(BOOKS_KEY, null)
  if (Array.isArray(saved)) return saved
  writeJson(BOOKS_KEY, demoBooks)
  return demoBooks.map((book) => ({ ...book, chapters: book.chapters.map((chapter) => ({ ...chapter })) }))
}

export function saveBooks(books: Book[]) {
  writeJson(BOOKS_KEY, books.map((book) => ({
    ...book,
    chapters: book.contentStorage
      ? book.chapters.map(({ content: _content, ...chapter }) => ({ ...chapter, content: '' }))
      : book.chapters,
  })))
}

function openContentDatabase(): Promise<IDBDatabase> {
  if (contentDatabasePromise) return contentDatabasePromise
  const pendingDatabase = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open(CONTENT_DB, 1)
    request.onupgradeneeded = () => {
      const database = request.result
      if (!database.objectStoreNames.contains(CONTENT_STORE)) {
        const store = database.createObjectStore(CONTENT_STORE, { keyPath: 'key' })
        store.createIndex('bookId', 'bookId', { unique: false })
      }
    }
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error ?? new Error('无法打开本地章节存储'))
    request.onblocked = () => reject(new Error('本地章节存储正在被其他窗口占用'))
  }).catch((error) => {
    contentDatabasePromise = undefined
    throw error
  })
  contentDatabasePromise = pendingDatabase
  return pendingDatabase
}

export async function saveBookContent(book: Pick<Book, 'id' | 'chapters'>) {
  const database = await openContentDatabase()
  await new Promise<void>((resolve, reject) => {
    const transaction = database.transaction(CONTENT_STORE, 'readwrite')
    const store = transaction.objectStore(CONTENT_STORE)
    for (const chapter of book.chapters) {
      const record: StoredChapterContent = {
        key: `${book.id}\u0000${chapter.id}`,
        bookId: book.id,
        chapterId: chapter.id,
        content: chapter.content,
      }
      store.put(record)
    }
    transaction.oncomplete = () => resolve()
    transaction.onerror = () => reject(transaction.error ?? new Error('无法保存章节正文'))
    transaction.onabort = () => reject(transaction.error ?? new Error('章节保存已取消'))
  })
}

export async function loadChapterContent(bookId: string, chapterId: string): Promise<string | undefined> {
  const database = await openContentDatabase()
  return new Promise((resolve, reject) => {
    const transaction = database.transaction(CONTENT_STORE, 'readonly')
    const request = transaction.objectStore(CONTENT_STORE).get(`${bookId}\u0000${chapterId}`)
    request.onsuccess = () => resolve((request.result as StoredChapterContent | undefined)?.content)
    request.onerror = () => reject(request.error ?? new Error('无法读取章节正文'))
  })
}

// Read the index without loading thousands of chapter bodies into memory.
export async function cachedChapterIds(bookId: string): Promise<Set<string>> {
  const database = await openContentDatabase()
  return new Promise((resolve, reject) => {
    const store = database.transaction(CONTENT_STORE, 'readonly').objectStore(CONTENT_STORE)
    const request = store.index('bookId').getAllKeys(bookId)
    request.onsuccess = () => resolve(new Set(request.result.map(key => String(key).slice(bookId.length + 1))))
    request.onerror = () => reject(request.error ?? new Error('无法读取缓存目录'))
  })
}

export async function deleteBookContent(bookId: string) {
  const database = await openContentDatabase()
  await new Promise<void>((resolve, reject) => {
    const transaction = database.transaction(CONTENT_STORE, 'readwrite')
    const index = transaction.objectStore(CONTENT_STORE).index('bookId')
    const request = index.openKeyCursor(IDBKeyRange.only(bookId))
    request.onsuccess = () => {
      const cursor = request.result
      if (!cursor) return
      transaction.objectStore(CONTENT_STORE).delete(cursor.primaryKey)
      cursor.continue()
    }
    transaction.oncomplete = () => resolve()
    transaction.onerror = () => reject(transaction.error ?? new Error('无法删除章节正文'))
    transaction.onabort = () => reject(transaction.error ?? new Error('章节删除已取消'))
  })
}
export function loadProgress(): ReadingPosition[] { return readJson<ReadingPosition[]>(PROGRESS_KEY, []) }
export function saveProgress(progress: ReadingPosition[]) { writeJson(PROGRESS_KEY, progress) }
export function loadSettings(): ReaderSettings {
  const defaults: ReaderSettings = { readerMode: 'excel', colorTheme: 'light', fontScale: 'medium',
    wordFontFamily: '', textBold: false, textItalic: false, textUnderline: false, textAlign: 'left',
    excelFontFamily: '宋体', excelFontSize: 12, compactMode: false, alwaysOnTop: false, closeToTray: true, autoSave: true,
    sourceMode: 'auto', preloadChapters: true, checkBookUpdates: true, updateProxyMode: 'auto', updateProxy: '' }
  return { ...defaults, ...readJson<Partial<ReaderSettings>>(SETTINGS_KEY, {}) }
}
export function saveSettings(settings: ReaderSettings) { writeJson(SETTINGS_KEY, settings) }

export function parseTxt(text: string, fileName: string): { title: string; author: string; chapters: Chapter[] } {
  const normalized = text.replace(/\r\n?/g, '\n').replace(/[\t ]+\n/g, '\n').trim()
  const lines = normalized.split('\n')
  const chapterPattern = /^\s*(第[一二三四五六七八九十百千万零〇0-9]+[章节回卷部篇].*|Chapter\s+\d+.*|卷[一二三四五六七八九十0-9]+.*|[0-9]{1,4}[、.．].*)\s*$/i
  const matches: { line: number; title: string; offset: number }[] = []
  let offset = 0
  lines.forEach((line, lineIndex) => {
    const match = line.match(chapterPattern)
    if (match) matches.push({ line: lineIndex, title: match[1].trim(), offset })
    offset += line.length + 1
  })
  const title = fileName.replace(/\.[^.]+$/, '') || '未命名书籍'
  if (!matches.length) return { title, author: '未知作者', chapters: [{ id: `${Date.now()}-1`, index: 0, title: '正文', content: normalized, startOffset: 0, endOffset: normalized.length }] }
  const chapters = matches.map((match, index) => {
    const next = matches[index + 1]
    return { id: `${Date.now()}-${index}`, index, title: match.title, content: lines.slice(match.line + 1, next?.line ?? lines.length).join('\n').trim(), startOffset: match.offset, endOffset: next?.offset ?? normalized.length }
  })
  return { title, author: '未知作者', chapters }
}

function normalizeBrowserDocument(text: string, fileName: string) {
  const extension = fileName.split('.').pop()?.toLowerCase()
  if (extension === 'md' || extension === 'markdown') {
    return text.replace(/^#{1,6}\s+/gm, '').replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\*\*([^*]+)\*\*/g, '$1').replace(/__([^_]+)__/g, '$1')
  }
  if ((extension === 'html' || extension === 'htm') && typeof DOMParser !== 'undefined') {
    const document = new DOMParser().parseFromString(text, 'text/html')
    document.querySelectorAll('script,style,noscript').forEach((node) => node.remove())
    document.querySelectorAll('*').forEach((node) => {
      for (const attribute of [...node.attributes]) if (attribute.name.toLowerCase().startsWith('on')) node.removeAttribute(attribute.name)
    })
    return document.body?.innerText || document.body?.textContent || ''
  }
  return text
}

export function makeBook(text: string, fileName: string): Book {
  text = normalizeBrowserDocument(text, fileName)
  const parsed = parseTxt(text, fileName)
  const timestamp = now()
  const extension = fileName.split('.').pop()?.toLowerCase()
  const sourceType = extension === 'md' || extension === 'markdown' ? 'Markdown' : extension === 'html' || extension === 'htm' ? 'HTML' : 'TXT'
  return { id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`, title: parsed.title, author: parsed.author, sourcePath: fileName, sourceType, totalChars: text.length, currentPercent: 0, createdAt: timestamp, updatedAt: timestamp, lastOpenedAt: timestamp, chapters: parsed.chapters }
}
export function progressFor(progress: ReadingPosition[], bookId: string, chapterId: string): ReadingPosition | undefined { return progress.find((entry) => entry.bookId === bookId && entry.chapterId === chapterId) }
export { now }
