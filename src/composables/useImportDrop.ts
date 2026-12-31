import { onBeforeUnmount, onMounted, shallowRef } from 'vue'
import { isTauriRuntime } from '../data/tauri'
import type { ImportFile } from '../data/sourceLibrary'

type DropTarget = 'library' | 'sources' | null

export function useImportDrop(target: () => DropTarget, importFiles: (files: ImportFile[], sourcesOnly: boolean) => Promise<void>, showToast: (message: string) => void) {
  const hovering = shallowRef<DropTarget>(null)
  let unlisten: (() => void) | undefined
  let disposed = false
  let depth = 0

  function reset() {
    depth = 0
    hovering.value = null
  }

  function drop(files: ImportFile[]) {
    reset()
    const destination = target()
    if (destination && files.length) void importFiles(files, destination === 'sources')
  }

  function dragEnter(event: DragEvent) {
    if (!event.dataTransfer?.types.includes('Files')) return
    event.preventDefault()
    depth++
    hovering.value = target()
  }
  function dragOver(event: DragEvent) {
    if (!event.dataTransfer?.types.includes('Files')) return
    event.preventDefault()
    event.dataTransfer.dropEffect = target() ? 'copy' : 'none'
  }
  function dragLeave() {
    if (--depth <= 0) reset()
  }
  function browserDrop(event: DragEvent) {
    if (!event.dataTransfer?.types.includes('Files')) return
    event.preventDefault()
    drop([...event.dataTransfer.files])
  }

  onMounted(async () => {
    if (!isTauriRuntime()) {
      window.addEventListener('dragenter', dragEnter)
      window.addEventListener('dragover', dragOver)
      window.addEventListener('dragleave', dragLeave)
      window.addEventListener('drop', browserDrop)
      return
    }
    try {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview')
      unlisten = await getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'drop') drop(payload.paths)
        else if (payload.type === 'leave') reset()
        else hovering.value = target()
      })
      if (disposed) unlisten()
    } catch {
      showToast('无法启用拖拽，请使用导入按钮选择文件')
    }
  })
  onBeforeUnmount(() => {
    disposed = true
    unlisten?.()
    window.removeEventListener('dragenter', dragEnter)
    window.removeEventListener('dragover', dragOver)
    window.removeEventListener('dragleave', dragLeave)
    window.removeEventListener('drop', browserDrop)
  })
  return hovering
}
