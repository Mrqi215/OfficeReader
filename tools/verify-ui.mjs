import assert from 'node:assert/strict'
import { mkdir } from 'node:fs/promises'
import { chromium } from 'playwright'
import { createServer } from 'vite'

const output = '.cache-tools/proxy-fix/ui'
await mkdir(output, { recursive: true })
const server = await createServer({ server: { host: '127.0.0.1', port: 1431, strictPort: true }, clearScreen: false })
let browser
try {
  await server.listen()
  browser = await chromium.launch({ headless: true, executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE, args: ['--no-sandbox'] })
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 }, reducedMotion: 'reduce' })
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('dialog', (dialog) => dialog.accept())
  const idle = async () => {
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
    await page.waitForFunction(() => !document.querySelector('.action-loading-indicator, .excel-loading'))
  }
  const capture = async (name) => {
    await page.evaluate(() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))))
    await page.screenshot({ path: `${output}/${name}.png` })
  }
  const noPageOverflow = async () => assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true)
  await page.goto('http://127.0.0.1:1431')
  await page.locator('.book-card').first().waitFor()
  assert.equal(await page.locator('.book-card').count(), 2)
  const toggle = page.getByRole('button', { name: '收起侧栏', exact: true })
  assert.equal(await toggle.evaluate((element) => Boolean(element.closest('.brand')) && element.getBoundingClientRect().top < 80), true)
  assert.equal(await page.locator('.rail-footer .rail-toggle').count(), 0)
  await toggle.click()
  await page.waitForFunction(() => document.querySelector('.side-rail')?.clientWidth === 72)
  await capture('sidebar-collapsed')
  await page.getByRole('button', { name: '展开侧栏', exact: true }).click()
  await page.waitForFunction(() => document.querySelector('.side-rail')?.clientWidth === 232)
  await capture('library-desktop')

  const button = name => page.getByRole('button', { name, exact: true })
  await button('在读').click()
  assert.equal(await page.locator('.book-title').allTextContents().then(titles => titles.join()), '窗边的夜航')
  await button('未读').click()
  assert.deepEqual(await page.locator('.book-title').allTextContents(), ['山茶文具店'])
  await button('已读完').click()
  await button('查看全部书籍').click()
  await page.keyboard.press('Control+f')
  assert.ok(await page.getByRole('searchbox').evaluate(input => document.activeElement === input))
  await page.getByRole('searchbox').fill('迟到')
  await page.keyboard.press('Escape')
  assert.equal(await page.getByRole('searchbox').inputValue(), '')
  await button('列表视图').click()
  await page.getByLabel('排序').selectOption('progress')
  await toggle.click()
  await page.reload()
  await page.locator('.book-list').waitFor()
  await button('展开侧栏').click()
  assert.deepEqual(await page.locator('.book-title').allTextContents(), ['窗边的夜航', '山茶文具店'])
  await page.getByLabel('排序').selectOption('recent')
  await button('网格视图').click()

  // Update proxy preferences must survive navigation and a full reload.
  await page.getByRole('button', { name: /软件更新，当前版本/ }).click()
  const proxyMode = page.getByRole('combobox', { name: '更新代理', exact: true })
  const proxyInput = page.getByRole('textbox', { name: '代理地址', exact: true })
  assert.equal(await proxyMode.inputValue(), 'auto')
  assert.equal(await proxyInput.count(), 0)
  await capture('update-proxy-auto')
  await proxyMode.selectOption('manual')
  assert.equal(await proxyInput.inputValue(), '')
  await proxyInput.fill('http://127.0.0.1:7890')
  await page.getByRole('button', { name: '检查更新', exact: true }).click()
  await page.getByRole('status').filter({ hasText: '请在桌面版中检查更新。' }).waitFor()
  await capture('update-proxy-desktop')
  await page.reload()
  await page.getByRole('button', { name: /软件更新，当前版本/ }).click()
  assert.equal(await proxyMode.inputValue(), 'manual')
  assert.equal(await proxyInput.inputValue(), 'http://127.0.0.1:7890')
  await proxyInput.fill('socks5h://127.0.0.1:1080')
  await page.setViewportSize({ width: 640, height: 480 })
  await noPageOverflow()
  await capture('update-proxy-small')
  await proxyMode.selectOption('auto')
  assert.equal(await proxyInput.count(), 0)
  await capture('update-proxy-auto-small')
  await page.reload()
  await page.getByRole('button', { name: /软件更新，当前版本/ }).click()
  assert.equal(await proxyMode.inputValue(), 'auto')
  await proxyMode.selectOption('manual')
  assert.equal(await proxyInput.inputValue(), 'socks5h://127.0.0.1:1080')
  await proxyMode.selectOption('auto')
  await page.setViewportSize({ width: 1280, height: 820 })
  await page.getByRole('button', { name: '我的书库', exact: true }).click()

  // Favorites and text search must use the same scope.
  await page.locator('.book-card').first().getByRole('button', { name: '加入收藏' }).click()
  await idle()
  await page.getByRole('button', { name: '收藏', exact: true }).click()
  await page.getByRole('searchbox', { name: '搜索书名、作者或正文' }).fill('夜航')
  await page.waitForFunction(() => document.querySelector('.library-search-meta')?.textContent?.includes('0 条结果'))
  assert.equal(await page.locator('.book-card, .library-search-result').count(), 0)
  await page.getByRole('searchbox', { name: '搜索书名、作者或正文' }).fill('纸')
  await page.locator('.library-search-results .reader-search-result').first().waitFor()
  assert.equal(await page.locator('.library-search-results .reader-search-result').count(), 2)
  await capture('library-search')
  await page.getByRole('button', { name: '清除搜索', exact: true }).click()
  await page.getByRole('button', { name: '清除筛选', exact: true }).click()
  await page.getByRole('button', { name: '列表视图' }).click()
  assert.equal(await page.locator('.book-grid.book-list').count(), 1)

  // Both modal entry and exit must preserve keyboard focus.
  await page.getByRole('button', { name: '书源搜索', exact: true }).click()
  await page.getByRole('textbox', { name: '搜索在线书名或作者' }).waitFor()
  assert.equal(await page.getByRole('textbox', { name: '搜索在线书名或作者' }).evaluate((element) => element === document.activeElement), true)
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.source-panel').count(), 0)
  assert.equal(await page.getByRole('button', { name: '书源搜索', exact: true }).evaluate((element) => element === document.activeElement), true)

  await page.getByRole('button', { name: '阅读设置', exact: true }).click()
  await page.getByRole('heading', { name: '阅读设置', exact: true }).waitFor()
  const closeAction = page.getByRole('combobox', { name: '关闭窗口时' })
  assert.equal(await closeAction.inputValue(), 'tray')
  await closeAction.selectOption('exit')
  await page.reload()
  await page.getByRole('button', { name: '阅读设置', exact: true }).click()
  assert.equal(await closeAction.inputValue(), 'exit')
  await capture('settings-desktop')
  await closeAction.selectOption('tray')
  assert.equal(await closeAction.inputValue(), 'tray')
  await page.getByLabel('Word 正文字号').selectOption('large')
  await page.getByLabel('默认阅读模式').selectOption('word')
  await page.getByRole('switch', { name: /自动保存进度/ }).uncheck()
  await page.getByLabel('颜色主题').selectOption('dark')
  await capture('settings-dark')
  await page.setViewportSize({ width: 640, height: 480 })
  await noPageOverflow()
  await capture('settings-small')
  await page.getByRole('button', { name: '我的书库', exact: true }).click()
  await page.locator('.book-open').first().click()
  await page.locator('.word-page').waitFor()
  await idle()
  if (await page.getByRole('button', { name: '关闭章节目录' }).isVisible()) await page.getByRole('button', { name: '关闭章节目录' }).click()
  assert.equal(await page.locator('.word-ribbon').evaluate((element) => element.clientHeight < 60), true)
  assert.equal(await page.locator('.word-workspace').evaluate((element) => element.clientHeight > 200), true)
  assert.equal(await page.locator('.reading-content').evaluate((element) => getComputedStyle(element).fontSize), '21px')
  await capture('word-small-dark')
  const paragraph = page.locator('.reading-content p[data-piece]').first()
  await page.getByLabel('字体', { exact: true }).selectOption('楷体')
  await button('加粗').click()
  await button('倾斜').click()
  await button('下划线').click()
  await button('居中').click()
  assert.deepEqual(await paragraph.evaluate(element => {
    const style = getComputedStyle(element)
    return [style.fontWeight, style.fontStyle, style.textDecorationLine, style.textAlign, style.fontFamily]
  }), ['700', 'italic', 'underline', 'center', '楷体'])
  for (const name of ['加粗', '倾斜', '下划线', '左对齐']) await button(name).click()
  await page.getByLabel('字体', { exact: true }).selectOption('')
  await page.getByRole('button', { name: '下一章', exact: true }).click()
  await page.getByRole('heading', { name: /第二章/ }).waitFor()
  await page.getByRole('button', { name: '目录', exact: true }).click()
  await page.getByRole('textbox', { name: '筛选章节' }).fill('第一章')
  assert.equal(await page.locator('.chapter-list button').count(), 1)
  await page.locator('.chapter-list button').click()
  assert.equal(await page.locator('.chapter-sidebar').count(), 0, 'Narrow directory should dismiss on selection')
  await page.getByRole('heading', { name: /第一章/ }).waitFor()
  await page.keyboard.press('Control+f')
  await page.getByRole('textbox', { name: '检索关键词' }).fill('纸')
  await page.getByRole('button', { name: '检索', exact: true }).click()
  await page.locator('.reader-search-result').first().waitFor()
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.reader-search-panel').count(), 0)
  await page.getByRole('button', { name: 'Excel', exact: true }).click()
  await page.locator('.excel-cell.has-text').first().waitFor()
  await idle()
  assert.equal(await page.locator('.excel-cell.has-text').first().evaluate((element) => element.clientWidth <= innerWidth - 34), true)
  await page.getByRole('button', { name: '增大字号', exact: true }).click()
  await idle()
  assert.equal(await page.getByRole('combobox', { name: '字号', exact: true }).inputValue(), '13')
  await capture('excel-small')
  await noPageOverflow()
  await page.getByTitle('返回书库', { exact: true }).click()

  // Import, long-chapter virtualization and reading position restoration.
  const text = '第一章 长章节\n' + Array.from({ length: 1800 }, (_, i) => `这是第${i + 1}段回归检查文字。页面在窄窗口下也应完整显示。`).join('\n\n') + '\n第二章 结束\n最后一段。'
  await page.locator('input[type=file][accept*=".txt"]').setInputFiles({ name: '阅读回归.txt', mimeType: 'text/plain', buffer: Buffer.from(text) })
  await page.locator('.excel-cell.has-text').first().waitFor()
  await idle()
  // Scroll the text even when the toolbar, rather than the scroll container, has focus.
  async function checkScrollKeys(mode) {
    const top = () => page.locator(`.${mode}-workspace`).evaluate(element => element.scrollTop)
    await button('目录').focus()
    const start = await top()
    await page.keyboard.down('ArrowDown')
    const first = await top()
    await page.keyboard.down('ArrowDown')
    await page.keyboard.up('ArrowDown')
    assert.ok(first > start && await top() > first, `${mode}: holding Down should scroll the reader`)
    await page.keyboard.press('ArrowUp')
    assert.equal(await top(), first)
    await page.keyboard.press('Control+f')
    await page.getByLabel('检索关键词').focus()
    await page.keyboard.press('ArrowDown')
    assert.equal(await top(), first, `${mode}: typing in search must not move the reader`)
    await page.keyboard.press('Escape')
  }
  await checkScrollKeys('excel')
  // Reflow must preserve unsaved Excel position, including a resize during row generation.
  const excelRatio = () => page.locator('.excel-workspace').evaluate((element) => element.scrollTop / (element.scrollHeight - element.clientHeight))
  await page.locator('.excel-workspace').evaluate((element) => { element.scrollTop = (element.scrollHeight - element.clientHeight) * .61 })
  await page.waitForFunction(() => document.querySelector('.excel-row[aria-rowindex]')?.getAttribute('aria-rowindex') > 100)
  const beforeReflow = await excelRatio()
  await page.setViewportSize({ width: 960, height: 700 })
  await page.setViewportSize({ width: 720, height: 540 })
  await idle()
  const resizedRatio = await excelRatio()
  assert.ok(Math.abs(resizedRatio - beforeReflow) < .005, `Resize lost unsaved Excel position: ${beforeReflow} → ${resizedRatio}`)
  await page.getByRole('combobox', { name: '字号', exact: true }).selectOption('24')
  await idle()
  const fontRatio = await excelRatio()
  assert.ok(Math.abs(fontRatio - beforeReflow) < .005, `Font change lost unsaved Excel position: ${beforeReflow} → ${fontRatio}`)
  assert.equal(await page.locator('.excel-cell.has-text').first().evaluate((element) => element.clientWidth <= innerWidth - 34), true)
  await capture('excel-reflow-position')
  await page.getByTitle('返回书库', { exact: true }).click()
  await page.getByRole('button', { name: /继续阅读《阅读回归》/ }).click()
  await idle()
  assert.ok(Math.abs(await excelRatio() - beforeReflow) < .005, 'Reopening Excel lost saved position')
  await page.setViewportSize({ width: 640, height: 480 })
  await idle()
  await page.getByRole('button', { name: 'Word', exact: true }).click()
  await page.locator('.word-page').waitFor()
  await idle()
  await checkScrollKeys('word')
  await page.locator('.word-workspace').evaluate((element) => { element.scrollTop = element.scrollHeight * .45 })
  await page.waitForFunction(() => document.querySelector('.word-virtual-spacer')?.clientHeight > 0)
  assert.equal(await page.locator('.reading-content > p:not(.chapter-kicker)').count() < 100, true)
  const savedTop = await page.locator('.word-workspace').evaluate((element) => element.scrollTop)
  await page.getByRole('button', { name: '‹ 书库', exact: true }).click()
  await page.getByRole('button', { name: /继续阅读《阅读回归》/ }).click()
  await page.locator('.word-page').waitFor()
  await idle()
  await page.waitForFunction((expected) => Math.abs((document.querySelector('.word-workspace')?.scrollTop ?? 0) - expected) < 100, savedTop)
  await capture('word-long-chapter')
  const topParagraph = () => page.locator('p[data-piece]').evaluateAll(els => {
    const top = document.querySelector('.word-workspace').getBoundingClientRect().top
    return Number(els.find(el => el.getBoundingClientRect().bottom >= top)?.dataset.piece)
  })
  await page.waitForFunction(() => {
    const viewport = document.querySelector('.word-workspace').getBoundingClientRect()
    return [...document.querySelectorAll('p[data-piece]')].some(el => {
      const rect = el.getBoundingClientRect()
      return rect.bottom >= viewport.top && rect.top <= viewport.bottom
    })
  })
  const beforeFont = await topParagraph()
  await button('减小字号').click()
  await idle()
  await capture('word-reflow')
  const afterFont = await topParagraph()
  assert.ok(Math.abs(afterFont - beforeFont) < 2, `Word font change lost the visible paragraph: ${beforeFont} → ${afterFont}`)
  await page.getByRole('button', { name: '‹ 书库', exact: true }).click()
  await page.locator('.book-card').filter({ hasText: '阅读回归' }).getByTitle('更多操作').click()
  await page.locator('.book-card').filter({ hasText: '阅读回归' }).getByRole('button', { name: '移除书籍' }).click()
  await idle()
  assert.equal(await page.locator('.book-card').count(), 2)

  // Jump across books and virtualized chapters from both library results and notes.
  const unique = '恰在此处停笔'
  const fixture = '第一章 开端\n开篇。\n第二章 深处\n' + Array.from({ length: 950 }, (_, i) =>
    `沿河散步，第${i}段。${i === 706 ? unique : ''}`).join('\n\n')
  await page.locator('input[type=file][accept*=".txt"]').setInputFiles({ name: '沿河.txt', mimeType: 'text/plain', buffer: Buffer.from(fixture) })
  await page.locator('.word-page').waitFor()
  await button('目录').click()
  await page.getByLabel('筛选章节').fill('2')
  await page.keyboard.press('Enter')
  await page.getByRole('heading', { name: '第二章 深处' }).waitFor()
  await page.getByTitle('紧凑阅读', { exact: true }).click()
  assert.equal(await page.locator('.reader-ribbon').count(), 0)
  await page.keyboard.press('Escape')
  await page.locator('.reader-ribbon').waitFor()
  await page.keyboard.press('Control+Alt+Space')
  await page.reload()
  await page.locator('.resume-reading').filter({ hasText: '第二章 深处' }).click()
  await page.getByRole('heading', { name: '第二章 深处' }).waitFor()
  await button('‹ 书库').click()
  await page.getByRole('searchbox').fill(unique)
  await page.locator('.library-search-results button').first().click()
  const mark = page.locator('.location-match').filter({ hasText: unique })
  await mark.waitFor()
  const onScreen = element => {
    const rect = element.getBoundingClientRect()
    const viewport = element.closest('.excel-workspace, .word-workspace').getBoundingClientRect()
    return rect.bottom > viewport.top && rect.top < viewport.bottom
  }
  await idle()
  assert.ok(await mark.evaluate(onScreen))
  await mark.evaluate(element => {
    const range = document.createRange()
    range.selectNodeContents(element)
    const selection = window.getSelection()
    selection.removeAllRanges()
    selection.addRange(range)
    element.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }))
  })
  await button('摘录笔记').click()
  assert.ok((await page.getByLabel('新笔记').inputValue()).includes(unique))
  await page.getByLabel('书籍标签').fill('散文，旅行')
  await button('保存标签').click()
  await button('保存笔记').click()
  await button('回到原文').waitFor()
  await capture('quoted-note')
  await page.keyboard.press('Escape')
  await button('‹ 书库').click()
  await button('清除搜索').click()
  await page.getByLabel('按标签筛选').selectOption('散文')
  assert.deepEqual(await page.locator('.book-title').allTextContents(), ['沿河'])
  await button('清除筛选').click()
  await page.locator('.book-card').filter({ hasText: '山茶文具店' }).locator('.book-open').click()
  await button('Excel').click()
  await page.locator('.excel-cell.has-text').first().waitFor()
  await idle()
  await button('‹ 书库').click()
  await page.locator('.book-card').filter({ hasText: '沿河' }).getByTitle('更多操作').click()
  await button('标签与笔记').click()
  await button('回到原文').click()
  await mark.waitFor()
  await idle()
  assert.ok(await mark.evaluate(onScreen), 'Excel note should open at the excerpt after row generation')
  await capture('excel-note-location')
  const cell = await mark.locator('.excel-cell-text').boundingBox()
  await page.mouse.move(cell.x + 1, cell.y + cell.height / 2)
  await page.mouse.down()
  await page.mouse.move(cell.x + 96, cell.y + cell.height / 2, { steps: 8 })
  await page.mouse.up()
  assert.ok(await button('摘录笔记').isVisible(), 'Excel text should support selection by dragging')
  await button('摘录笔记').click()
  assert.ok((await page.getByLabel('新笔记').inputValue()).includes('沿河散步'))
  await page.getByLabel('新笔记').press('Control+Enter')
  await page.locator('.annotation-note').nth(1).waitFor()
  await page.locator('.annotation-note').first().getByRole('button', { name: '回到原文' }).click()
  await idle()
  assert.ok(await mark.evaluate(onScreen), 'Identical quotes should locate the selected occurrence')
  await button('读完').click()
  await button('已读完').click()
  assert.deepEqual(await page.locator('.book-title').allTextContents(), ['沿河'])
  await button('全部').click()
  await capture('library-small-dark')
  console.log('PASS: shelf preferences, reading states, search focus, numeric jump, compact mode, resume, tag, notes and Word/Excel deep links')

  // A deliberately empty library must remain empty across reloads.
  await page.evaluate(() => localStorage.setItem('office-reader.books.v1', '[]'))
  await page.reload()
  await page.getByRole('heading', { name: '书库还是空的' }).waitFor()
  assert.equal(await page.locator('.book-card').count(), 0)
  await capture('library-empty')

  console.log('PASS: interactive UI, import, position restoration, Excel reflow and empty library')

  // Exercise real composables with controlled delayed I/O, inside a mounted component.
  const regressionResults = await page.evaluate(async () => {
    const transformed = await (await fetch('/src/composables/useLibrarySearch.ts')).text()
    const vueSpecifier = transformed.match(/from "([^"]*vue\.js[^"]*)"/)[1]
    const { createApp, h, ref, nextTick, watch } = await import(vueSpecifier)
    const { useLibrarySearch } = await import('/src/composables/useLibrarySearch.ts')
    const { useReaderSearch } = await import('/src/composables/useReaderSearch.ts')
    const host = document.createElement('div')
    document.body.append(host)
    const chapter = { id: 'chapter', index: 0, title: '章节', content: 'old new', startOffset: 0, endOffset: 7 }
    const book = { id: 'book', title: '测试', author: '测试作者', chapters: [chapter] }
    let library, reader, query, books, finishLoad, enteredLoad, readerFinish
    const started = new Promise((resolve) => { enteredLoad = resolve })
    const delayed = new Promise((resolve) => { finishLoad = resolve })
    const readerDelay = new Promise((resolve) => { readerFinish = resolve })
    let loads = 0
    const app = createApp({
      setup() {
        query = ref('')
        books = ref([book])
        library = useLibrarySearch({ query, books, filtered: ref(false), openBook: async () => {}, showToast: () => {}, ensureChapterContent: async () => { if (++loads === 1) { enteredLoad(); await delayed } } })
        reader = useReaderSearch({ selectedBook: ref(book), readerSearchInput: ref(null), selectMatch: () => {}, ensureChapterContent: () => readerDelay })
        return () => h('div')
      },
    })
    app.mount(host)
    query.value = 'old'
    await Promise.race([started, new Promise((_, reject) => setTimeout(() => reject(new Error('Delayed search did not start')), 5000))])
    query.value = 'new'
    finishLoad()
    await nextTick()
    await Promise.resolve()
    const staleLibraryDiscarded = library.results.value.length === 0 && library.loading.value
    query.value = ''
    reader.query.value = 'old'
    const pending = reader.search()
    reader.close()
    readerFinish()
    await pending
    const closedReaderDiscarded = reader.results.value.length === 0 && !reader.loading.value && !reader.open.value
    const previousLoads = loads
    books.value = Array.from({ length: 31 }, (_, index) => ({ ...book, id: `book-${index}` }))
    const completed = new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error('Search result limit test timed out')), 5000)
      const stop = watch(library.loading, (value) => { if (!value) { clearTimeout(timeout); stop(); resolve() } })
    })
    query.value = 'new'
    await completed
    const searchStopsAtLimit = library.results.value.length === 30 && loads - previousLoads === 30
    app.unmount()
    host.remove()

    const { saveBookContent, loadChapterContent } = await import('/src/data/reader.ts')
    await saveBookContent({ id: 'cache-test', chapters: [{ ...chapter, id: 'first', content: '已缓存正文' }] })
    await saveBookContent({ id: 'cache-test', chapters: [{ ...chapter, id: 'second', content: '后续章节' }] })
    const partialCachePreserved = await loadChapterContent('cache-test', 'first') === '已缓存正文'

    const { default: AnnotationPanel } = await import('/src/components/AnnotationPanel.vue')
    const noteHost = document.createElement('div')
    document.body.append(noteHost)
    const noteApp = createApp(AnnotationPanel, { book, tags: [], notes: [], favorite: false,
      saveNote: async () => { throw new Error('模拟保存失败') }, saveTags: async () => {},
    })
    noteApp.mount(noteHost)
    const textarea = noteHost.querySelector('textarea')
    textarea.value = '不能丢失的笔记草稿'
    textarea.dispatchEvent(new Event('input', { bubbles: true }))
    await nextTick()
    ;[...noteHost.querySelectorAll('button')].find((button) => button.textContent === '保存笔记').click()
    await new Promise((resolve) => requestAnimationFrame(resolve))
    const failedNoteDraftPreserved = textarea.value === '不能丢失的笔记草稿' && noteHost.querySelector('[role=alert]')?.textContent === '模拟保存失败'
    noteApp.unmount()
    noteHost.remove()
    return { staleLibraryDiscarded, closedReaderDiscarded, searchStopsAtLimit, partialCachePreserved, failedNoteDraftPreserved }
  })
  assert.deepEqual(regressionResults, { staleLibraryDiscarded: true, closedReaderDiscarded: true, searchStopsAtLimit: true, partialCachePreserved: true, failedNoteDraftPreserved: true })
  // Exercise the update component's actual IPC argument flow without installing.
  const updateResults = await page.evaluate(async () => {
    const transformed = await (await fetch('/src/composables/useLibrarySearch.ts')).text()
    const vueSpecifier = transformed.match(/from "([^"]*vue\.js[^"]*)"/)[1]
    const { createApp, h, ref, nextTick } = await import(vueSpecifier)
    const { default: UpdateSettings } = await import('/src/components/UpdateSettings.vue')
    const { mockIPC, clearMocks } = await import('/node_modules/@tauri-apps/api/mocks.js')
    const proxy = ref('  ')
    const mode = ref('auto')
    const calls = []
    let finishCheck, finishInstall, failCheck = false, saved = false
    const checkResponse = { currentVersion: '0.0.1', latestVersion: '0.0.3', available: true, canInstall: true }
    const host = document.createElement('div')
    document.body.append(host)
    const originalConfirm = window.confirm
    window.confirm = () => true
    const waitUntil = async (condition) => {
      const deadline = performance.now() + 3000
      while (!condition()) {
        if (performance.now() > deadline) throw new Error('Update component test timed out')
        await new Promise(requestAnimationFrame)
      }
      await nextTick()
    }
    mockIPC((command, args) => {
      if (command === 'check_update') {
        calls.push({ command, proxyUrl: args.proxyUrl })
        if (failCheck) throw '代理连接失败'
        if (calls.length === 1) return new Promise((resolve) => { finishCheck = () => resolve(checkResponse) })
        return checkResponse
      }
      if (command === 'apply_update') {
        calls.push({ command, proxyUrl: args.proxyUrl, version: args.expectedVersion })
        args.onProgress.onmessage({ phase: 'downloading', downloadedBytes: 1024, totalBytes: 2048, attempt: 1 })
        return new Promise((resolve) => { finishInstall = resolve })
      }
    })
    const app = createApp({ setup: () => () => h(UpdateSettings, {
      proxyMode: mode.value, 'onUpdate:proxyMode': (value) => { mode.value = value },
      proxyUrl: proxy.value, 'onUpdate:proxyUrl': (value) => { proxy.value = value },
      beforeInstall: async () => { saved = true },
    }) })
    try {
      app.mount(host)
      const check = () => host.querySelector('.update-actions button').click()
      check()
      await waitUntil(() => !!finishCheck)
      const checkingLocked = host.querySelector('select').disabled
      finishCheck()
      await waitUntil(() => !host.querySelector('select').disabled)
      const select = host.querySelector('select')
      select.value = 'manual'
      select.dispatchEvent(new Event('change', { bubbles: true }))
      await nextTick()
      const staleResultCleared = !host.querySelector('.primary-button')
      check()
      await waitUntil(() => !!host.querySelector('[role=alert]'))
      const emptyManualRejected = calls.length === 1 && host.querySelector('[role=alert]').textContent.includes('请填写手动代理地址')
      const input = host.querySelector('input')
      input.value = '  socks5h://127.0.0.1:1080  '
      input.dispatchEvent(new Event('input', { bubbles: true }))
      await nextTick()
      check()
      await waitUntil(() => calls.length === 2 && !host.querySelector('input').disabled)
      host.querySelector('.primary-button').click()
      await waitUntil(() => !!finishInstall)
      const installingLocked = host.querySelector('input').disabled && host.querySelector('select').disabled
      const progressShown = host.querySelector('progress')?.value === 50
      finishInstall()
      await waitUntil(() => !host.querySelector('input').disabled)
      failCheck = true
      check()
      await waitUntil(() => !!host.querySelector('[role=alert]'))
      const connectionFailureVisible = host.querySelector('[role=alert]').textContent === '代理连接失败'
      failCheck = false
      select.value = 'auto'
      select.dispatchEvent(new Event('change', { bubbles: true }))
      await nextTick()
      check()
      await waitUntil(() => calls.length === 5 && !host.querySelector('select').disabled)
      const autoIgnoresSavedAddress = !host.querySelector('input') && proxy.value.trim() === 'socks5h://127.0.0.1:1080'
      return { calls, checkingLocked, installingLocked, progressShown, saved, connectionFailureVisible, staleResultCleared, emptyManualRejected, autoIgnoresSavedAddress }
    } finally {
      app.unmount()
      host.remove()
      clearMocks()
      delete window.__TAURI_INTERNALS__
      delete window.__TAURI_EVENT_PLUGIN_INTERNALS__
      window.confirm = originalConfirm
    }
  })
  assert.deepEqual(updateResults, {
    calls: [
      { command: 'check_update', proxyUrl: null },
      { command: 'check_update', proxyUrl: 'socks5h://127.0.0.1:1080' },
      { command: 'apply_update', proxyUrl: 'socks5h://127.0.0.1:1080', version: '0.0.3' },
      { command: 'check_update', proxyUrl: 'socks5h://127.0.0.1:1080' },
      { command: 'check_update', proxyUrl: null },
    ], checkingLocked: true, installingLocked: true, progressShown: true, saved: true, connectionFailureVisible: true, staleResultCleared: true, emptyManualRejected: true, autoIgnoresSavedAddress: true,
  })
  console.log('PASS: proxy defaults, persistence, narrow layout, check/install IPC arguments, busy lock, progress and connection errors')
  // A stalled remote catalog must not be on the open/close or local import path.
  await page.goto('http://127.0.0.1:1431')
  await page.locator('.library-page').waitFor()
  await page.evaluate(async () => {
    const { mockIPC } = await import('/node_modules/@tauri-apps/api/mocks.js')
    window.sourceCalls = []
    mockIPC(command => {
      window.sourceCalls.push(command)
      if (command === 'source_catalog') return new Promise(resolve => { window.finishCatalog = resolve })
      if (command === 'source_search') throw '书源请求超时，请检查网络后重试'
    })
  })
  await button('在线书源').click()
  await page.locator('.source-catalog summary').click()
  assert.deepEqual(await page.evaluate(() => window.sourceCalls), [])
  await button('联网刷新书源').click()
  await page.locator('.source-search-bar input').fill('星河')
  await button('搜索').click()
  await page.getByRole('alert').filter({ hasText: '书源请求超时' }).waitFor()
  await page.keyboard.press('Escape')
  await button('在线书源').click()
  await page.evaluate(() => window.finishCatalog([{ name: '过期书源', url: 'https://old.test/' }]))
  await idle()
  assert.deepEqual(await page.evaluate(() => window.sourceCalls), ['source_catalog', 'source_search'])
  assert.equal(await page.getByText('过期书源').count(), 0)
  await page.reload()
  await page.locator('.library-page').waitFor()
  const drop = async files => page.evaluate(files => {
    const dataTransfer = new DataTransfer()
    for (const [name, content] of files) dataTransfer.items.add(new File([content], name))
    const send = type => document.body.dispatchEvent(new DragEvent(type, { dataTransfer, bubbles: true, cancelable: true }))
    send('dragenter')
    send('dragover')
    send('drop')
  }, files)
  const before = await page.locator('.book-card').count()
  await drop([['一册.TXT', '第一章 纸船\n水上漂着小船。'], ['二册.md', '# 第二章 湖心\n群山。'], ['无效.bin', 'x']])
  await page.locator('.toast').filter({ hasText: '已导入 2 个文件，跳过 1 个' }).waitFor()
  assert.equal(await page.locator('.book-card').count(), before + 2)
  await drop([['书源.JSON', '\uFEFF' + JSON.stringify([
    { bookSourceName: '旧名称', bookSourceUrl: 'https://books.test', ruleSearch: 'ignored-script' },
    { bookSourceName: '本地书源', bookSourceUrl: 'https://books.test/', bookSourceGroup: '历史' },
    { name: '其他站点', url: 'https://api-bc.wtzw.com.example.test/' }, { name: '无效', url: 'javascript:bad' },
  ])]])
  await page.locator('.source-report').filter({ hasText: '新增 2 条，合并重复 1 条，跳过无效条目 1 条' }).waitFor()
  assert.equal(await page.locator('.source-status.supported').count(), 1)
  assert.equal(await page.locator('.source-catalog-row').count(), 3)
  await page.setViewportSize({ width: 640, height: 480 })
  await capture('sources-local')
  await drop([['broken.json', '{']])
  await page.locator('.toast').filter({ hasText: '请检查 JSON 格式' }).waitFor()
  await drop([['backup.json', '{"books":[],"reading_positions":[]}']])
  await page.locator('.toast').filter({ hasText: '这是书库备份' }).waitFor()
  await page.reload()
  await button('在线书源').click()
  await page.getByText('本地书源', { exact: true }).waitFor()
  const picker = page.waitForEvent('filechooser')
  await button('导入 JSON').click()
  await (await picker).setFiles({ name: '书单.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify({ books: [
    { id: 21, title: '湖上行舟', author: '林原' }, { id: '22', title: '群山之间' },
  ] })) })
  await page.locator('.source-result').first().waitFor()
  await page.locator('.source-search-bar input').fill('林原')
  assert.deepEqual(await page.locator('.source-result h3').allTextContents(), ['湖上行舟'])
  await noPageOverflow()
  await capture('sources-booklist')
  await page.reload()
  await page.evaluate(async () => {
    const { mockIPC, mockWindows } = await import('/node_modules/@tauri-apps/api/mocks.js')
    mockWindows('main')
    window.bookCalls = []
    mockIPC((command, args) => {
      if (command === 'source_chapters') {
        window.bookCalls.push([command, args.bookId])
        return [{ id: '101', title: '第一章' }]
      }
      if (command === 'source_chapter_content') {
        window.bookCalls.push([command, args.bookId, args.chapterId])
        return '第一缕晨光照在湖面上。'
      }
    })
  })
  await button('在线书源').click()
  await button('导入的书单 · 2').click()
  await button('加入书库').first().click()
  await page.getByText('第一缕晨光照在湖面上。', { exact: true }).first().waitFor()
  assert.deepEqual(await page.evaluate(() => window.bookCalls), [['source_chapters', '21'], ['source_chapter_content', '21', '101']])
  await button('‹ 书库').click()
  // Real IndexedDB, UI and reloads; only the native network boundary is simulated.
  await page.setViewportSize({ width: 1280, height: 820 })
  const setupOnline = async () => page.evaluate(async () => {
    const { mockIPC, mockWindows } = await import('/node_modules/@tauri-apps/api/mocks.js')
    mockWindows('main')
    window.chapterRequests = []
    window.directorySize = 12
    window.directoryRequests = 0
    mockIPC(async (command, args) => {
      if (command === 'source_probe') return args.mode === 'direct' ? 246 : 0
      if (command === 'source_chapters') {
        window.directoryRequests++
        return Array.from({ length: window.directorySize }, (_, i) => ({ id: String(i + 101), title: '第' + (i + 1) + '章' }))
      }
      if (command === 'source_chapter_content') {
        window.chapterRequests.push([args.chapterId, args.mode])
        if (args.chapterId === window.blockChapter) await new Promise(resolve => { window.releaseChapter = resolve })
        if (args.chapterId === window.failChapter) throw '网络中断'
        return '章节正文 ' + args.chapterId
      }
    })
  })
  await setupOnline()
  await button('在线书源').click()
  await page.locator('.source-catalog select').selectOption('direct')
  await button('检测七猫').click()
  await page.getByText('七猫可用 · 246 ms').waitFor()
  await capture('online-probe')
  await page.keyboard.press('Escape')
  await button('检查新章节').click()
  const card = page.locator('.book-card[aria-label="湖上行舟"]')
  await card.getByText('新增 11 章').waitFor()
  await card.locator('.book-open').click()
  await page.getByText('第一缕晨光照在湖面上。', { exact: true }).first().waitFor()
  await page.waitForFunction(() => window.chapterRequests.length >= 5)
  await idle()
  assert.deepEqual(await page.evaluate(() => window.chapterRequests), ['102','103','104','105','106'].map(id => [id, 'direct']))
  await button('‹ 书库').click()
  await card.getByText('已缓存 6 / 12 章').waitFor()
  await page.evaluate(() => { window.blockChapter = '107' })
  await card.getByRole('button', { name: '离线缓存' }).click()
  await page.waitForFunction(() => !!window.releaseChapter)
  await card.getByText('暂停', { exact: true }).click()
  await page.evaluate(() => window.releaseChapter())
  await card.getByText('已暂停 7 / 12 章').waitFor()
  await capture('online-pause')
  await page.reload()
  await card.getByText('已暂停 7 / 12 章').waitFor()
  await setupOnline()
  await page.evaluate(() => { window.failChapter = '108' })
  await card.getByText('继续下载').click()
  await card.getByText('下载中断 7 / 12 章').waitFor()
  await page.evaluate(() => { window.failChapter = undefined; window.blockChapter = '109' })
  await card.getByText('继续下载').click()
  await page.waitForFunction(() => !!window.releaseChapter)
  await card.locator('.book-open').click()
  await page.getByText('第一缕晨光照在湖面上。', { exact: true }).first().waitFor()
  await page.evaluate(() => window.releaseChapter())
  await page.waitForFunction(() => window.chapterRequests.length === 6)
  await button('‹ 书库').click()
  await card.getByText('已缓存 12 / 12 章').waitFor()
  assert.deepEqual(await page.evaluate(() => window.chapterRequests.map(([id]) => id)), ['108','108','109','110','111','112'])
  await page.evaluate(() => { window.directorySize = 2 })
  await button('检查新章节').click()
  await page.getByText('1 本检查失败').waitFor()
  await card.getByText('已缓存 12 / 12 章').waitFor()
  await card.locator('summary').click()
  const download = page.waitForEvent('download')
  await card.getByText('下载 TXT').click()
  assert.equal((await download).suggestedFilename(), '湖上行舟.txt')
  await page.reload()
  await card.locator('.book-open').click()
  await page.getByText('第一缕晨光照在湖面上。', { exact: true }).first().waitFor()
  if (!await page.locator('.chapter-list').count()) await button('目录').click()
  await page.locator('.chapter-list button').last().click()
  await page.getByText('章节正文 112', { exact: true }).first().waitFor()
  await button('‹ 书库').click()
  await card.locator('summary').click()
  await card.getByText('清除缓存').click()
  await card.getByText('已缓存 0 / 12 章').waitFor()
  await page.evaluate(() => {
    const books = JSON.parse(localStorage.getItem('office-reader.books.v1'))
    books.find(book => book.id === 'source-21').checkedAt = 1
    localStorage.setItem('office-reader.books.v1', JSON.stringify(books))
  })
  await page.reload()
  await card.waitFor()
  await setupOnline()
  await page.evaluate(() => { window.directorySize = 14 })
  await button('阅读设置').click()
  const automatic = page.getByRole('switch', { name: /自动检查新章节/ })
  await automatic.uncheck()
  await automatic.check()
  await button('我的书库').click()
  await card.getByText('新增 2 章').waitFor()
  assert.equal(await page.evaluate(() => window.directoryRequests), 1)
  await page.setViewportSize({ width: 640, height: 480 })
  await card.scrollIntoViewIfNeeded()
  await noPageOverflow()
  await capture('online-updates')
  await page.evaluate(() => { window.directorySize = 120 })
  await button('检查新章节').click()
  await card.getByText('已缓存 0 / 120 章').waitFor()
  for (const count of [50, 100]) {
    await card.getByLabel('缓存范围').selectOption('next' + count)
    await card.getByText('离线缓存').click()
    await card.getByText('已缓存 ' + count + ' / 120 章').waitFor()
    assert.deepEqual(await page.evaluate(() => window.chapterRequests.map(([id]) => id)), Array.from({ length: count }, (_, i) => String(113 + i)))
  }
  await page.reload()
  console.log('PASS: source probe, automatic and manual directory checks, safe append, five-chapter prefetch, pause/restart/failure recovery, background download, TXT export, offline reading and cache clearing')
  await button('在线书源').click()
  await button('清空导入').click()
  assert.equal(await page.locator('.source-catalog-row').count(), 1)
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.book-card').count(), before + 3)
  await drop([['雨天.txt', '第一章 屋檐\n窗外的雨声。']])
  await page.getByText('窗外的雨声。', { exact: true }).first().waitFor()
  console.log('PASS: offline source panel, stalled refresh, JSON import/merge/filter/persistence, backup isolation, document drop')
  assert.deepEqual(errors, [])
  console.log('PASS: library filters/search, modal focus, settings, narrow Word/Excel, typography, chapter navigation, import/delete, virtualization, progress restoration, empty-library persistence, stale-request cancellation, search result limit, partial chapter caching and failed-note draft recovery; no browser exceptions.')
} finally {
  await browser?.close()
  await server.close()
}
