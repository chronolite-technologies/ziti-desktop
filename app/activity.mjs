const LEVELS = ['emergency', 'alert', 'critical', 'error', 'warning', 'notice', 'info', 'debug']

/**
 * Name a syslog priority.
 * @param {number} level 0 to 7
 * @returns {string} level name
 */
export function levelName(level) {
  return LEVELS[level] ?? 'info'
}

/**
 * Pick a badge tone for a syslog priority.
 * @param {number} level 0 to 7
 * @returns {'danger' | 'warning' | 'neutral'} tone of the level badge
 */
export function levelTone(level) {
  if (level <= 3)
    return 'danger'
  return level === 4 ? 'warning' : 'neutral'
}

/**
 * Format epoch milliseconds as local date and time.
 * @param {number} ms
 * @returns {string} for example `07.12. 14:03:22`
 */
export function formatTime(ms) {
  const d = new Date(ms)
  const p = n => String(n).padStart(2, '0')
  return `${p(d.getDate())}.${p(d.getMonth() + 1)}. ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`
}

/**
 * Keep the entries whose text contains the query, ignoring case.
 * @template {{ message?: string, text?: string, identity?: string }} T
 * @param {T[]} entries
 * @param {string} query
 * @returns {T[]} matching entries
 */
export function filterEntries(entries, query) {
  const q = query.trim().toLowerCase()
  if (!q)
    return entries
  return entries.filter(e => [e.message, e.text, e.identity].some(f => f?.toLowerCase().includes(q)))
}

const ROUTER_PATTERNS = [/\bedge router ([^\s@]+)@/, /\brouter:? ([^\s,]+)/]

/**
 * Collect the edge router names that the log lines mention.
 * @param {{ message: string }[]} lines
 * @returns {string[]} sorted router names without duplicates
 */
export function routerNames(lines) {
  const names = new Set()
  for (const { message } of lines) {
    for (const pattern of ROUTER_PATTERNS) {
      const m = pattern.exec(message)
      if (m) {
        names.add(m[1])
        break
      }
    }
  }
  return [...names].sort()
}

/**
 * Keep the lines that mention a name as a whole word.
 * Letters, digits, `.`, `_` and `-` count as part of a name.
 * @template {{ message: string }} T
 * @param {T[]} lines
 * @param {string} name empty keeps all lines
 * @returns {T[]} matching lines
 */
export function filterByName(lines, name) {
  if (!name)
    return lines
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const pattern = new RegExp(`(?<![\\w.-])${escaped}(?![\\w.-])`)
  return lines.filter(l => pattern.test(l.message))
}
