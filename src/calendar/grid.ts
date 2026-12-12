export interface GridDay {
  dateStr: string
  day: number
  isCurrentMonth: boolean
  isToday: boolean
}
export interface MonthGrid {
  year: number
  month: number
  weeks: GridDay[][]
  rangeStart: string
  rangeEndExclusive: string
}
export const two = (n: number) => String(n).padStart(2, '0')
export function formatLocalDate(d: Date) {
  return [d.getFullYear(), two(d.getMonth() + 1), two(d.getDate())].join('-')
}
export function addDays(date: string, days: number) {
  const d = new Date(date + 'T00:00:00Z')
  d.setUTCDate(d.getUTCDate() + days)
  return d.toISOString().slice(0, 10)
}
export const compareDates = (a: string, b: string) =>
  a === b ? 0 : a < b ? -1 : 1
export function shiftMonth(year: number, month: number, delta: number) {
  const d = new Date(Date.UTC(year, month - 1 + delta, 1))
  return { year: d.getUTCFullYear(), month: d.getUTCMonth() + 1 }
}
export function buildMonthGrid(
  year: number,
  month: number,
  todayStr: string,
): MonthGrid {
  const first = new Date(Date.UTC(year, month - 1, 1))
  const offset = first.getUTCDay()
  const rangeStart = addDays(first.toISOString().slice(0, 10), -offset)
  const count =
    offset + new Date(Date.UTC(year, month, 0)).getUTCDate() > 35 ? 6 : 5
  const weeks = Array.from({ length: count }, (_, r) =>
    Array.from({ length: 7 }, (_, c) => {
      const dateStr = addDays(rangeStart, r * 7 + c)
      return {
        dateStr,
        day: Number(dateStr.slice(-2)),
        isCurrentMonth: Number(dateStr.slice(5, 7)) === month,
        isToday: dateStr === todayStr,
      }
    }),
  )
  return {
    year,
    month,
    weeks,
    rangeStart,
    rangeEndExclusive: addDays(rangeStart, 7 * count),
  }
}
