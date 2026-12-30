import { nextTick, shallowRef } from 'vue'

export function useActionLoading() {
  const actionLoading = shallowRef(false)
  const actionLoadingLabel = shallowRef('')
  const actions = new Map<symbol, string>()

  function refresh() {
    actionLoading.value = actions.size > 0
    actionLoadingLabel.value = [...actions.values()].at(-1) ?? ''
  }

  async function withActionLoading<T>(label: string, action: () => Promise<T>): Promise<T> {
    const token = Symbol(label)
    actions.set(token, label)
    refresh()
    try {
      await nextTick()
      // Allow the indicator to paint before synchronous parsing or serialization.
      await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())))
      return await action()
    } finally {
      actions.delete(token)
      refresh()
    }
  }

  return { actionLoading, actionLoadingLabel, withActionLoading }
}
