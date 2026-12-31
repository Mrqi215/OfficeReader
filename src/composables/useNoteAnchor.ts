import type { NoteAnchor } from '../data/tauri'

export function createNoteAnchor(content: string, quote: string, start = 0): NoteAnchor | null {
  const directOffset = content.indexOf(quote, start)
  const charOffset = directOffset >= 0 ? directOffset : findWhitespaceInsensitiveOffset(content, quote, start)
  if (charOffset < 0) return null
  const paragraphIndex = content.slice(0, charOffset).split(/\n\s*\n/).length - 1
  return { paragraphIndex, charOffset, quote }
}

function findWhitespaceInsensitiveOffset(content: string, quote: string, start: number) {
  const normalizedQuote = quote.replace(/\s+/g, ' ').trim()
  if (!normalizedQuote) return -1
  let normalizedContent = ''
  const positions: number[] = []
  for (let index = start; index < content.length; index += 1) {
    const character = content[index]
    if (/\s/.test(character)) {
      if (normalizedContent && !normalizedContent.endsWith(' ')) {
        normalizedContent += ' '
        positions.push(index)
      }
    } else {
      normalizedContent += character
      positions.push(index)
    }
  }
  const leadingSpaces = normalizedContent.length - normalizedContent.trimStart().length
  const matchOffset = normalizedContent.trim().indexOf(normalizedQuote)
  return matchOffset < 0 ? -1 : positions[matchOffset + leadingSpaces] ?? -1
}
