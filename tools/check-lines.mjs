import { readdir, readFile } from 'node:fs/promises'
import { join, relative } from 'node:path'

const roots = ['src', 'src-tauri/src']
const limits = new Map([
  ['.vue', 1000],
  ['.ts', 700],
  ['.rs', 1000],
])
const warnings = []
const failures = []

async function walk(directory) {
  try {
    const entries = await readdir(directory, { withFileTypes: true })
    for (const entry of entries) {
      const path = join(directory, entry.name)
      if (entry.isDirectory()) await walk(path)
      else {
        const extension = entry.name.slice(entry.name.lastIndexOf('.'))
        const limit = limits.get(extension)
        if (!limit) continue
        const lines = (await readFile(path, 'utf8')).split('\n').length
        const label = relative(process.cwd(), path)
        if (lines > limit) failures.push(label + ': ' + lines + ' lines (limit ' + limit + ')')
        else if (lines > 900 && (extension === '.vue' || extension === '.rs')) warnings.push(label + ': ' + lines + ' lines')
      }
    }
  } catch (error) {
    if (error.code !== 'ENOENT') throw error
  }
}

for (const root of roots) await walk(root)
for (const warning of warnings) console.warn('warning: ' + warning)
if (failures.length) {
  console.error(failures.map((failure) => 'error: ' + failure).join('\n'))
  process.exitCode = 1
}
