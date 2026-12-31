import type { ParsedLibrary } from './sourceLibrary'

function field(value: unknown) {
  return typeof value === 'string' ? value.trim() : ''
}

function parse(bytes: ArrayBuffer): ParsedLibrary {
  let data
  try {
    data = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes))
  } catch {
    throw new Error('请检查 JSON 格式和 UTF-8 编码')
  }
  if (Array.isArray(data?.reading_positions)) throw new Error('这是书库备份，请到「阅读设置」中恢复')
  let rows = Array.isArray(data) ? data : [data]
  if (Array.isArray(data?.sources) || Array.isArray(data?.books)) {
    rows = [data.sources, data.books].filter(Array.isArray).flat()
  }
  const result: ParsedLibrary = { sources: [], books: [], skipped: 0 }
  for (const row of rows) {
    const name = field(row?.bookSourceName ?? row?.name)
    const address = field(row?.bookSourceUrl ?? row?.url)
    if (name && /^https?:\/\//i.test(address)) {
      try {
        const url = new URL(address)
        if (!url.username && !url.password) {
          result.sources.push({ name, url: url.href, group: field(row.bookSourceGroup ?? row.group) || '小说' })
          continue
        }
      } catch { /* Skip malformed URLs without discarding the other entries. */ }
    }
    const title = field(row?.title)
    const rawId = row?.sourceId ?? row?.bookId ?? row?.id
    const id = Number.isSafeInteger(rawId) ? String(rawId) : field(rawId)
    if (title && /^[\w-]+$/.test(id) && !row.sourceType && !row.chapters && !address) {
      result.books.push({ id, title, author: field(row.author) || '未知作者', intro: field(row.intro), words: /^\d+$/.test(String(row.words)) ? String(row.words) : undefined })
    } else result.skipped++
  }
  if (!result.sources.length && !result.books.length) throw new Error('未找到有效条目。书源需要名称和网址，在线书单需要书籍 ID 和书名。')
  return result
}

self.onmessage = ({ data }) => {
  try { self.postMessage(parse(data)) }
  catch (error) { self.postMessage({ error: error instanceof Error ? error.message : '解析失败' }) }
}
