export async function api<T = any>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`/api${path}`, {
    ...init,
    headers: { 'Content-Type': 'application/json', ...(init?.headers || {}) },
  })
  const text = await res.text()
  let body: any = null
  try { body = text ? JSON.parse(text) : null } catch { body = text }
  if (!res.ok) throw new Error(body?.error || `${res.status} ${res.statusText}`)
  return body as T
}

export function csvUrl(path: string): string {
  return `/api/export?${path}`
}

/** Print either the list or the detail panel, then restore the page state. */
export function printTarget(target: 'list' | 'detail'): void {
  const cls = target === 'list' ? 'print-list' : 'print-detail'
  document.body.classList.remove('print-list', 'print-detail')
  document.body.classList.add(cls)
  const cleanup = () => {
    document.body.classList.remove('print-list', 'print-detail')
    window.removeEventListener('afterprint', cleanup)
  }
  window.addEventListener('afterprint', cleanup)
  setTimeout(cleanup, 5000)
  // Force style recalculation so the print class is reflected in the snapshot.
  void document.body.offsetHeight
  window.print()
}

/** Download the given rows as a UTF-8 CSV file. */
export function downloadCsv(filename: string, rows: any[], columns: { key: string; title: string }[]): void {
  const cell = (v: any): string => {
    if (v === null || v === undefined) return ''
    const s = typeof v === 'object' ? JSON.stringify(v) : String(v)
    return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s
  }
  const lines = [
    columns.map(c => cell(c.title)).join(','),
    ...rows.map(r => columns.map(c => cell(r[c.key])).join(',')),
  ]
  const blob = new Blob(['\uFEFF' + lines.join('\r\n')], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = filename
  document.body.appendChild(a)
  a.click()
  a.remove()
  // Revoking immediately can cancel the download in some browsers.
  setTimeout(() => URL.revokeObjectURL(url), 1000)
}
