import { shallowRef, type Ref } from 'vue'
import type { Book, ReaderMode } from '../data/reader'

type ReaderLocatorOptions = {
  readerScroll: Readonly<Ref<HTMLElement | null>>
  readerMode: Readonly<Ref<ReaderMode>>
  paragraphs: Readonly<Ref<string[]>>
  wordParagraphHeights: Readonly<Ref<number[]>>
  wordParagraphPrefix: Readonly<Ref<number[]>>
  excelDisplayRows: Readonly<Ref<string[]>>
  excelRowHeight: Readonly<Ref<number>>
  excelHeaderHeight: number
}

export type Destination = { chapterId: string; offset?: number; keyword?: string }

// Layout trims whitespace and wraps Excel lines. Follow the actual source rather
// than assuming a fixed separator between displayed paragraphs or rows.
function* textPositions(source: string, pieces: string[]) {
  let start = 0
  for (const [index, text] of pieces.entries()) {
    if (!text) continue
    const offset = source.indexOf(text, start)
    if (offset < 0) continue
    start = offset + text.length
    yield { index, offset, end: start }
  }
}

export function useReaderLocator(options: ReaderLocatorOptions) {
  const highlighted = shallowRef(-1)
  let pending: Destination | undefined

  function queue(target?: Destination) {
    pending = target
    highlighted.value = -1
  }

  function positions(content: string) {
    return textPositions(content, options.readerMode.value === 'excel' ? options.excelDisplayRows.value : options.paragraphs.value)
  }

  function selectionStart(content: string, range: Range) {
    const node = range.startContainer
    const element = (node instanceof Element ? node : node.parentElement)?.closest<HTMLElement>('[data-piece]')
    if (!element) return 0
    for (const piece of positions(content)) {
      if (piece.index !== Number(element.dataset.piece)) continue
      const prefix = range.cloneRange()
      prefix.selectNodeContents(element)
      prefix.setEnd(node, range.startOffset)
      return piece.offset + prefix.toString().length
    }
    return 0
  }

  // Called only after the requested chapter is laid out, including virtual rows.
  function apply(chapter: Book['chapters'][number]) {
    const scroll = options.readerScroll.value
    if (!scroll || !pending || chapter.id !== pending.chapterId) return
    const { offset, keyword } = pending
    pending = undefined
    const match = offset ?? (keyword ? chapter.content.toLocaleLowerCase().indexOf(keyword.toLocaleLowerCase()) : -1)
    scroll.scrollLeft = 0
    scroll.scrollTop = 0
    if (match < 0) return
    for (const piece of positions(chapter.content)) {
      if (piece.end <= match) continue
      highlighted.value = piece.index
      let top: number
      if (options.readerMode.value === 'excel') {
        top = options.excelHeaderHeight + (piece.index + 1) * options.excelRowHeight.value
      } else {
        const marker = scroll.querySelector<HTMLElement>('.word-virtual-spacer')
        const fraction = Math.max(0, match - piece.offset) / (piece.end - piece.offset)
        top = (marker?.offsetTop ?? 0) + options.wordParagraphPrefix.value[piece.index] + options.wordParagraphHeights.value[piece.index] * fraction
      }
      scroll.scrollTop = Math.max(0, top - scroll.clientHeight * .25)
      break
    }
  }
  return { queue, apply, highlighted, selectionStart }
}
