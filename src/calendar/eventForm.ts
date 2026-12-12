import type { CalendarEvent, EventInput, EventPatch } from '../types/calendar'
import { compareDates } from './grid'

export type EventFormValidation =
  | { ok: true; value: EventInput }
  | { ok: false; error: string }
export function createDefaultForm(dateStr: string): EventInput {
  return {
    title: '',
    memo: '',
    allDay: true,
    startDate: dateStr,
    endDate: dateStr,
    startTime: '09:00',
    endTime: '10:00',
  }
}
export function eventToForm({
  title,
  memo,
  allDay,
  startDate,
  endDate,
  startTime,
  endTime,
  colorId,
}: CalendarEvent): EventInput {
  return {
    title,
    memo,
    allDay,
    startDate,
    endDate,
    colorId,
    startTime: startTime ?? '09:00',
    endTime: endTime ?? '10:00',
  }
}
function validDate(s: string) {
  const dt = new Date(s + 'T00:00:00Z')
  return (
    /^\d{4}-\d{2}-\d{2}$/.test(s) &&
    !isNaN(dt.getTime()) &&
    dt.toISOString().startsWith(s)
  )
}
function clock(t = '') {
  if (!/^([01]\d|2[0-3]):[0-5]\d(:[0-5]\d(\.\d{1,9})?)?$/.test(t)) return ''
  return t.length === 5
    ? t + ':00'
    : t.includes('.')
      ? t.replace(/0+$/, '').replace(/\.$/, '')
      : t
}
export function validateEventForm(input: EventInput): EventFormValidation {
  const { allDay, startDate, endDate, memo } = input
  const title = input.title.trim()
  if (!title) return { ok: false, error: '제목을 입력해 주세요.' }
  if (!validDate(startDate) || !validDate(endDate))
    return { ok: false, error: '날짜를 확인해 주세요.' }
  if (compareDates(startDate, endDate) > 0)
    return { ok: false, error: '종료 날짜는 시작 날짜보다 빠를 수 없습니다.' }
  const value: EventInput = { title, memo, allDay, startDate, endDate }
  if (input.colorId) value.colorId = input.colorId
  if (allDay) return { ok: true, value }
  const startTime = clock(input.startTime),
    endTime = clock(input.endTime)
  if (!startTime || !endTime)
    return { ok: false, error: '시간을 확인해 주세요. 예) 09:30, 09:30:15.125' }
  if (startDate === endDate && endTime <= startTime)
    return { ok: false, error: '종료 시간은 시작 시간보다 늦어야 합니다.' }
  return { ok: true, value: { ...value, startTime, endTime } }
}
export function buildEventPatch(
  original: CalendarEvent,
  input: EventInput,
): EventPatch {
  const patch: EventPatch = {}
  if (input.title !== original.title) patch.title = input.title
  if (input.memo !== original.memo) patch.memo = input.memo
  if (input.colorId !== original.colorId) patch.colorId = input.colorId || null
  for (const field of ['start', 'end'] as const) {
    const dateKey = field === 'start' ? 'startDate' : 'endDate'
    const timeKey = field === 'start' ? 'startTime' : 'endTime'
    const date = input[dateKey],
      time = clock(input[timeKey])
    if (
      input.allDay !== original.allDay ||
      date !== original[dateKey] ||
      (!input.allDay && time !== clock(original[timeKey]))
    )
      patch[field] = input.allDay ? { date } : { date, time }
  }
  return patch
}
