export function isTauriRuntime() {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function invokeCommand<T>(command: string, args?: Record<string, unknown>): Promise<T | undefined> {
  if (!isTauriRuntime()) return undefined
  try {
    const { invoke } = await import('@tauri-apps/api/core')
    return await invoke<T>(command, args)
  } catch (error) {
    if (isTauriRuntime()) throw error
    return undefined
  }
}

export interface RuntimeBook {
  id: string
  title: string
  author?: string | null
  source_type: string
  source_path: string
  total_chars: number
  current_percent: number
  created_at: string
  updated_at: string
  last_opened_at?: string | null
}

export interface RuntimeChapterSummary {
  id: string
  book_id: string
  chapter_index: number
  title: string
  start_offset: number
  end_offset: number
}

export interface RuntimeChapter extends RuntimeChapterSummary {
  content: string
}

export interface RuntimeSearchResult {
  book_id: string
  book_title: string
  chapter_id: string
  chapter_index: number
  chapter_title: string
  excerpt: string
}

export interface RuntimeTag {
  id: string
  name: string
  created_at: string
}

export interface NoteAnchor {
  paragraphIndex: number
  charOffset: number
  quote: string
}

export interface RuntimeNote {
  id: string
  book_id: string
  chapter_id?: string | null
  content: string
  paragraph_index?: number | null
  char_offset?: number | null
  quote?: string | null
  created_at: string
  updated_at: string
}

export type SourceChapter = { id: string; title: string; words?: string }

export type SourceSearchBook = {
  id: string
  title: string
  author: string
  cover_url?: string
  intro: string
  words?: string
}

export type ShortcutDefinition = { action: string; shortcut: string; enabled: boolean }
