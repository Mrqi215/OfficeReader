import { nextTick, onBeforeUnmount, onMounted, type Ref } from 'vue'

const focusable = 'summary, button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), a[href], [tabindex="0"]'

export function useDialogFocus(panel: Ref<HTMLElement | null>, close: () => void) {
  let previous: HTMLElement | null = null

  function handleKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      close()
    }
    if (event.key !== 'Tab' || !panel.value) return
    const elements = [...panel.value.querySelectorAll<HTMLElement>(focusable)]
      .filter((element) => element.getClientRects().length > 0)
    const first = elements[0]
    const last = elements.at(-1)
    if (!first || !last) { event.preventDefault(); return }
    if (event.shiftKey && (document.activeElement === first || !panel.value.contains(document.activeElement))) {
      event.preventDefault()
      last.focus()
    } else if (!event.shiftKey && (document.activeElement === last || !panel.value.contains(document.activeElement))) {
      event.preventDefault()
      first.focus()
    }
  }

  onMounted(async () => {
    previous = document.activeElement instanceof HTMLElement ? document.activeElement : null
    document.addEventListener('keydown', handleKeydown, true)
    await nextTick()
    const initial = panel.value?.querySelector<HTMLElement>('[data-initial-focus]')
      ?? panel.value?.querySelector<HTMLElement>(focusable)
    initial?.focus()
  })
  onBeforeUnmount(() => {
    document.removeEventListener('keydown', handleKeydown, true)
    if (previous?.isConnected) previous.focus()
  })
}
