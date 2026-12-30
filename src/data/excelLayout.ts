export function splitReadableLine(line: string, maxChars: number) {
  const rows: string[] = []
  let remaining = line
  const sentenceMarks = '。！？；'
  const pauseMarks = '，、：'

  while (remaining.length > maxChars) {
    const searchEnd = Math.min(remaining.length, Math.round(maxChars * 1.28))
    const window = remaining.slice(0, searchEnd)
    let splitAt = -1
    for (const mark of sentenceMarks) {
      splitAt = Math.max(splitAt, window.lastIndexOf(mark))
    }
    if (splitAt < Math.floor(maxChars * 0.55)) {
      for (const mark of pauseMarks) {
        splitAt = Math.max(splitAt, window.lastIndexOf(mark))
      }
    }
    if (splitAt < Math.floor(maxChars * 0.55)) splitAt = maxChars - 1
    rows.push(remaining.slice(0, splitAt + 1).trim())
    remaining = remaining.slice(splitAt + 1).trim()
  }
  if (remaining) rows.push(remaining)
  return rows
}
