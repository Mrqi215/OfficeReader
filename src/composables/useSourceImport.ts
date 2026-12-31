import { shallowRef } from 'vue'
import { loadSourceLibrary, mergeEntries, parseSourceFile, saveSourceLibrary, sourceKey, type ImportFile } from '../data/sourceLibrary'

export function useSourceImport() {
  const library = shallowRef(loadSourceLibrary())
  const report = shallowRef('')
  async function importSource(file: ImportFile) {
    const parsed = await parseSourceFile(file)
    const previous = library.value
    const sources = mergeEntries(previous.sources, parsed.sources, sourceKey)
    const books = mergeEntries(previous.books, parsed.books, book => book.id)
    const added = sources.length - previous.sources.length + books.length - previous.books.length
    const updated = parsed.sources.length + parsed.books.length - added
    const next = { sources, books }
    saveSourceLibrary(next)
    library.value = next
    report.value = [added && '新增 ' + added + ' 条', updated && '合并重复 ' + updated + ' 条', parsed.skipped && '跳过无效条目 ' + parsed.skipped + ' 条'].filter(Boolean).join('，')
  }
  function clearImported() {
    if (!window.confirm('清空导入的书源和在线书单？已加入我的书库的书籍会保留。')) return
    const empty = { sources: [], books: [] }
    saveSourceLibrary(empty)
    library.value = empty
    report.value = ''
  }
  return { library, report, importSource, clearImported }
}
