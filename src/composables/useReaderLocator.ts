import type { Book, ReaderMode } from '../data/reader'

type ReadonlyValue<T> = { readonly value: T }

type ReaderLocatorOptions = {
  readerScroll: ReadonlyValue<HTMLElement | null>
  selectedBook: ReadonlyValue<Book | null>
  currentChapter: ReadonlyValue<Book['chapters'][number] | null>
  readerMode: ReadonlyValue<ReaderMode>
  wordParagraphHeights: ReadonlyValue<number[]>
  wordParagraphPrefix: ReadonlyValue<number[]>
  excelLoading: ReadonlyValue<boolean>
  excelDisplayRows: ReadonlyValue<string[]>
  excelRowHeight: ReadonlyValue<number>
  excelHeaderHeight: number
  nextFrame: () => Promise<void>
}

export type ReaderSearchLocation = { matchOffset: number }

export function useReaderLocator(options: ReaderLocatorOptions) {
  function locate(result: ReaderSearchLocation, book: Book, chapter: Book['chapters'][number]) {
    const scroll = options.readerScroll.value
    if (!scroll || options.selectedBook.value?.id !== book.id || options.currentChapter.value?.id !== chapter.id) return
    const contentOffset = Math.max(0, result.matchOffset - chapter.title.length - 1)

    if (options.readerMode.value === 'word') {
      const chapterParagraphs = chapter.content.split(/\n\s*\n/).map((text) => text.trim()).filter(Boolean)
      let paragraphIndex = 0
      let localOffset = contentOffset
      for (let index = 0; index < chapterParagraphs.length; index += 1) {
        const length = chapterParagraphs[index].length
        if (localOffset <= length) {
          paragraphIndex = index
          break
        }
        localOffset -= length + 2
        paragraphIndex = Math.min(index + 1, chapterParagraphs.length - 1)
      }
      const paragraphHeight = options.wordParagraphHeights.value[paragraphIndex] ?? 72
      const paragraphTop = options.wordParagraphPrefix.value[paragraphIndex] ?? 0
      const fraction = Math.min(1, localOffset / Math.max(1, chapterParagraphs[paragraphIndex]?.length ?? 1))
      const marker = scroll.querySelector('.word-virtual-spacer') as HTMLElement | null
      const bodyTop = marker?.offsetTop ?? 190
      const target = bodyTop + paragraphTop + paragraphHeight * fraction - scroll.clientHeight * 0.25
      scroll.scrollTop = Math.max(0, Math.min(scroll.scrollHeight, target))
      return
    }

    const positionExcelResult = (attempt: number) => {
      if (options.selectedBook.value?.id !== book.id || options.currentChapter.value?.id !== chapter.id) return
      if (options.excelLoading.value && attempt < 4) {
        void options.nextFrame().then(() => positionExcelResult(attempt + 1))
        return
      }
      if (!options.excelDisplayRows.value.length) {
        const ratio = result.matchOffset / Math.max(1, chapter.title.length + chapter.content.length)
        scroll.scrollTop = Math.max(0, Math.min(scroll.scrollHeight, scroll.scrollHeight * ratio))
        return
      }
      let consumed = 0
      let rowIndex = 0
      for (let index = 0; index < options.excelDisplayRows.value.length; index += 1) {
        const row = options.excelDisplayRows.value[index]
        if (contentOffset <= consumed + row.length) {
          rowIndex = index + 1
          break
        }
        consumed += row.length + 1
        rowIndex = index + 2
      }
      const target = options.excelHeaderHeight + rowIndex * options.excelRowHeight.value - scroll.clientHeight * 0.25
      scroll.scrollTop = Math.max(0, Math.min(scroll.scrollHeight, target))
    }

    positionExcelResult(0)
  }

  return { locate }
}
