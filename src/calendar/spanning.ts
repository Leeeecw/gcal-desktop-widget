import type { CalendarEvent } from '../types/calendar'
import { addDays, type GridDay } from './grid'
export interface SpanningBar {
  event: CalendarEvent
  startCol: number
  span: number
  lane: number
  continuesLeft: boolean
  continuesRight: boolean
}
export interface WeekLayout {
  bars: SpanningBar[]
  overflowByCol: number[]
}
export function computeEffectiveEndDate(event: CalendarEvent): string {
  const midnight =
    !event.allDay && /^00:00(?::00(?:\.0+)?)?$/.test(event.endTime ?? '')
  return midnight && event.endDate > event.startDate
    ? addDays(event.endDate, -1)
    : event.endDate
}

export function laneCapacity(
  rowHeight: number,
  reserved: number,
  pitch: number,
): number {
  if (pitch <= 0 || rowHeight <= reserved) return 0
  return Math.min(3, Math.floor((rowHeight - reserved) / pitch))
}

export function layoutWeekEvents(
  weekDays: GridDay[],
  events: CalendarEvent[],
  maxLanes: number,
): WeekLayout {
  const masks = Array<number>(maxLanes).fill(0)
  const overflowByCol = Array<number>(7).fill(0)
  const candidates: SpanningBar[] = []
  const bars: SpanningBar[] = []
  for (const event of events) {
    const end = computeEffectiveEndDate(event)
    const startCol = weekDays.findIndex((d) => d.dateStr >= event.startDate)
    const beyond = weekDays.findIndex((d) => d.dateStr > end)
    const span = (beyond < 0 ? 7 : beyond) - startCol
    if (startCol < 0 || span < 1) continue
    candidates.push({
      event,
      startCol,
      span,
      lane: 0,
      continuesLeft: event.startDate < weekDays[0].dateStr,
      continuesRight: end > weekDays[6].dateStr,
    })
  }
  candidates.sort(
    (a, b) =>
      a.startCol - b.startCol ||
      b.span - a.span ||
      Number(b.event.allDay) - Number(a.event.allDay) ||
      (a.event.startTime ?? '').localeCompare(b.event.startTime ?? '') ||
      a.event.id.localeCompare(b.event.id),
  )
  for (const bar of candidates) {
    const mask = ((1 << bar.span) - 1) << bar.startCol
    const lane = masks.findIndex((m) => (m & mask) === 0)
    if (lane < 0) {
      for (let c = bar.startCol; c < bar.startCol + bar.span; c++)
        overflowByCol[c]++
    } else {
      masks[lane] |= mask
      bars.push({ ...bar, lane })
    }
  }
  return { bars, overflowByCol }
}
