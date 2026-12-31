import SourceParser from './sourceParser.worker?worker&inline'
import { invokeCommand, type SourceSearchBook } from './tauri'

export type ImportFile = string | File
export type CatalogEntry = { name: string; url: string; group: string }
export type SourceLibrary = { sources: CatalogEntry[]; books: SourceSearchBook[] }
export type ParsedLibrary = SourceLibrary & { skipped: number }
const key = 'office-reader.source-library.v1'

export function loadSourceLibrary(): SourceLibrary {
  const stored = localStorage.getItem(key)
  if (stored) {
    try {
      const value = JSON.parse(stored)
      if (Array.isArray(value?.sources) && Array.isArray(value?.books)) return value
    } catch { /* A damaged catalog must not block the built-in search. */ }
  }
  return { sources: [], books: [] }
}

export function saveSourceLibrary(library: SourceLibrary) {
  try {
    localStorage.setItem(key, JSON.stringify(library))
  } catch {
    throw new Error('本机存储空间不足，未保存书源，请减少条目后重试')
  }
}

export function mergeEntries<T>(previous: T[], incoming: T[], identify: (entry: T) => string) {
  const entries = new Map(previous.map(entry => [identify(entry), entry]))
  for (const entry of incoming) entries.set(identify(entry), entry)
  return [...entries.values()]
}

export function sourceKey(source: CatalogEntry) {
  return source.url.replace(/\/$/, '')
}

export function isSupported(source: CatalogEntry) {
  try {
    const url = new URL(source.url)
    return ['http:', 'https:'].includes(url.protocol) && url.hostname === 'api-bc.wtzw.com'
  } catch { return false }
}

export async function parseSourceFile(file: ImportFile): Promise<ParsedLibrary> {
  if (typeof file !== 'string' && file.size > 16 * 1024 * 1024) throw new Error('书源文件不能超过 16 MB')
  const bytes = typeof file === 'string'
    ? await invokeCommand<ArrayBuffer>('read_source_json', { sourcePath: file })
    : await file.arrayBuffer()
  if (!bytes) throw new Error('无法读取书源文件')
  // Large rule sets contain scripts and selectors that never need to enter the UI thread.
  const worker = new SourceParser()
  try {
    return await new Promise<ParsedLibrary>((resolve, reject) => {
      worker.onmessage = ({ data }) => data.error ? reject(new Error(data.error)) : resolve(data)
      worker.onerror = () => reject(new Error('无法解析书源文件'))
      worker.postMessage(bytes, [bytes])
    })
  } finally {
    worker.terminate()
  }
}
