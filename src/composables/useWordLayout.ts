import { computed, nextTick, onBeforeUnmount, shallowRef, watch, type Ref } from 'vue'
import type { Book, ReaderSettings } from '../data/reader'

export function useWordLayout(options: {
  chapter: Readonly<Ref<Book['chapters'][number] | null>>
  fontScale: Readonly<Ref<ReaderSettings['fontScale']>>
  readerScroll: Ref<HTMLElement | null>
}) {
  const scrollTop = shallowRef(0)
  const viewportHeight = shallowRef(600)
  const contentWidth = shallowRef(600)
  const headingHeight = shallowRef(190)
  const paragraphs = computed(() => options.chapter.value?.content.split(/\n\s*\n/).map((text) => text.trim()).filter(Boolean) ?? [])
  const fontSize = computed(() => ({ small: 16, medium: 18, large: 21 })[options.fontScale.value])
  const lineHeight = computed(() => fontSize.value * 2.08)
  const paragraphWidths = computed(() => paragraphs.value.map((paragraph) => {
    let width = 0
    for (const character of paragraph) width += character.codePointAt(0)! > 255 ? 1 : .55
    return width
  }))
  const paragraphHeights = computed(() => paragraphWidths.value.map((width) => {
    const lines = Math.max(1, Math.ceil(width * fontSize.value * 1.02 / contentWidth.value))
    return lines * lineHeight.value + fontSize.value * 2
  }))
  const paragraphPrefix = computed(() => {
    const prefix = [0]
    for (const height of paragraphHeights.value) prefix.push(prefix[prefix.length - 1] + height)
    return prefix
  })
  const range = computed(() => {
    const prefix = paragraphPrefix.value
    const top = Math.max(0, scrollTop.value - headingHeight.value)
    const bottom = top + viewportHeight.value
    // Binary search avoids walking every preceding paragraph on each scroll.
    let low = 0
    let high = paragraphs.value.length
    while (low < high) {
      const middle = Math.floor((low + high) / 2)
      if (prefix[middle + 1] < top) low = middle + 1
      else high = middle
    }
    let end = low
    while (end < paragraphs.value.length && prefix[end] < bottom) end += 1
    return { start: Math.max(0, low - 8), end: Math.min(paragraphs.value.length, end + 8) }
  })
  const visibleParagraphs = computed(() => paragraphs.value.slice(range.value.start, range.value.end)
    .map((text, offset) => ({ index: range.value.start + offset, text })))
  const topSpacer = computed(() => paragraphPrefix.value[range.value.start] ?? 0)
  const bottomSpacer = computed(() => (paragraphPrefix.value.at(-1) ?? 0) - (paragraphPrefix.value[range.value.end] ?? 0))

  function syncViewport(target = options.readerScroll.value) {
    if (!target) return
    scrollTop.value = target.scrollTop
    viewportHeight.value = target.clientHeight
    const content = target.querySelector<HTMLElement>('.reading-content')
    if (!content) return
    contentWidth.value = Math.max(1, content.clientWidth)
    const spacer = content.querySelector<HTMLElement>('.word-virtual-spacer')
    if (spacer) headingHeight.value = spacer.getBoundingClientRect().top - target.getBoundingClientRect().top + target.scrollTop
  }

  // Read the actual visible paragraph before changing the virtual spacer heights.
  // Line breaks in CJK text need not match the estimated paragraph widths.
  watch([paragraphPrefix, options.chapter], async ([prefix, chapter], [previous, oldChapter]) => {
    const viewport = options.readerScroll.value
    if (!viewport || oldChapter !== chapter || previous.length !== prefix.length) return
    const top = viewport.getBoundingClientRect().top
    const anchor = [...viewport.querySelectorAll<HTMLElement>('p[data-piece]')]
      .find(element => element.getBoundingClientRect().bottom > top)
    if (!anchor || viewport.scrollTop < headingHeight.value) return
    const index = Number(anchor.dataset.piece)
    const rect = anchor.getBoundingClientRect()
    const fraction = (top - rect.top) / rect.height
    await nextTick()
    if (viewport !== options.readerScroll.value || prefix !== paragraphPrefix.value) return
    viewport.scrollTop = headingHeight.value + prefix[index] + fraction * paragraphHeights.value[index]
    syncViewport(viewport)
    await nextTick()
    const rendered = viewport.querySelector<HTMLElement>(`p[data-piece="${index}"]`)
    if (!rendered || prefix !== paragraphPrefix.value) return
    const actual = rendered.getBoundingClientRect()
    viewport.scrollTop += actual.top - top + fraction * actual.height
    syncViewport(viewport)
  })

  let observer: ResizeObserver | undefined
  watch(options.readerScroll, (element) => {
    observer?.disconnect()
    syncViewport(element)
    if (element) {
      observer = new ResizeObserver(() => syncViewport(element))
      observer.observe(element)
    }
  }, { flush: 'post' })
  onBeforeUnmount(() => observer?.disconnect())
  return { paragraphs, lineHeight, paragraphHeights, paragraphPrefix, visibleParagraphs, topSpacer, bottomSpacer, syncViewport }
}
