/** How the windows say what the backend measured: sizes, rates, shares, durations and times. */

const UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB'] as const

/** A number in the person's locale (WRITE-21): the decimal mark and the grouping are theirs. A test names a locale. */
const num = (n: number, digits: number, locale?: string): string =>
  new Intl.NumberFormat(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits }).format(n)

/** A size in bytes in decimal units, as Apple counts storage (WRITE-22): `612 MB`, `1.2 GB`. One decimal under 10, none above. */
export function bytes(n: number, locale?: string): string {
  let value = Math.max(0, n)
  let unit = 0
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1000
    unit += 1
  }
  const text = unit === 0 || value >= 10 ? num(Math.round(value), 0, locale) : num(value, 1, locale)
  return `${text} ${UNITS[unit]}`
}

/** A rate in bytes per second; a dash when there is none yet (a rate needs two readings). */
export const rate = (n: number | undefined, locale?: string): string => (n === undefined ? '—' : `${bytes(n, locale)}/s`)

/** A share, to a tenth (`38.2%`); a dash when there is none yet. A process of several threads passes 100. */
export const percent = (n: number | undefined, locale?: string): string => (n === undefined ? '—' : `${num(n, 1, locale)}%`)

/** A share, whole (`34%`), for the tiles; a dash when there is none yet. */
export const whole = (n: number | undefined, locale?: string): string => (n === undefined ? '—' : `${num(Math.round(n), 0, locale)}%`)

/** A figure with two decimals (a load average), in the person's locale. */
export const twoDecimals = (n: number, locale?: string): string => num(n, 2, locale)

/** `used` as a share of `total`, 0 to 100; 0 for a total of nothing (a machine with no swap). */
export const share = (used: number, total: number): number => (total <= 0 ? 0 : Math.min(100, Math.max(0, (used / total) * 100)))

/** How long, in the two largest units that are not zero: `3 d 4 h`, `2 h 5 m`, `45 s`. */
export function duration(secs: number): string {
  const total = Math.max(0, Math.floor(secs))
  const d = Math.floor(total / 86400)
  const h = Math.floor((total % 86400) / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  if (d > 0) return `${d} d ${h} h`
  if (h > 0) return `${h} h ${m} m`
  if (m > 0) return `${m} m ${s} s`
  return `${s} s`
}

const startOfDay = (d: Date): number => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()

/** When a process started, as people say it: `Today at 08:14`, `Yesterday at 22:03`, `3 Nov at 09:00`, `3 Nov 2025`; the clock and the month are the person's locale's (WRITE-23). */
export function started(startSecs: number, now: Date = new Date(), locale?: string): string {
  const at = new Date(startSecs * 1000)
  const days = Math.round((startOfDay(now) - startOfDay(at)) / 86400000)
  const time = new Intl.DateTimeFormat(locale, { timeStyle: 'short' }).format(at)
  if (days === 0 || days === 1) {
    const day = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(-days, 'day')
    return `${day.charAt(0).toLocaleUpperCase(locale)}${day.slice(1)} at ${time}`
  }
  const sameYear = at.getFullYear() === now.getFullYear()
  const date = new Intl.DateTimeFormat(locale, sameYear ? { day: 'numeric', month: 'short' } : { day: 'numeric', month: 'short', year: 'numeric' }).format(at)
  return sameYear ? `${date} at ${time}` : date
}

const STATUS: Readonly<Record<string, string>> = {
  run: 'Running',
  sleep: 'Sleeping',
  idle: 'Idle',
  stop: 'Stopped',
  zombie: 'Zombie',
  tracing: 'Being Traced',
  dead: 'Dead',
  wakekill: 'Waking',
  waking: 'Waking',
  parked: 'Parked',
  lock_blocked: 'Waiting on a Lock',
  uninterruptible_disk_sleep: 'Waiting on Disk',
  suspended: 'Suspended'
}

/** What state a process is in, in words; a platform's state that is not known is `Unknown`. */
export const statusLabel = (status: string | undefined): string => (status === undefined ? 'Unknown' : (STATUS[status] ?? 'Unknown'))

/** How many processes there are, as a section header. */
export const processesSummary = (count: number, locale?: string): string => {
  const n = num(count, 0, locale)
  return count === 1 ? `${n} Process` : `${n} Processes`
}

/** The command of a process as one line. */
export const commandLine = (command: readonly string[]): string => command.join(' ')

/** The time of a moment with its seconds, for "Updated …", in the person's locale. */
export const clockTime = (at: number, locale?: string): string => new Intl.DateTimeFormat(locale, { timeStyle: 'medium' }).format(at)
