import { it, expect } from 'vitest'
import {
  createDefaultForm,
  eventToForm,
  validateEventForm,
  buildEventPatch,
} from '../src/calendar/eventForm'
import f from './fixtures/ipc.json'
const base = { ...createDefaultForm('2026-12-14'), title: ' 여행 ' }
const overnight = {
  ...base,
  allDay: false,
  endDate: '2026-12-15',
  startTime: '22:00',
  endTime: '02:00',
}
it('rejects malformed dates, missing titles, bad clocks and backwards events', () => {
  for (const input of [
    { ...base, title: ' ' },
    { ...base, endDate: '2026-12-13' },
    { ...base, endDate: '2026-12-32' },
    { ...base, allDay: false, startTime: '10:00' },
    { ...overnight, startTime: '24:00' },
  ])
    expect(validateEventForm(input).ok).toBe(false)
  expect(validateEventForm(base)).toEqual({
    ok: true,
    value: {
      title: '여행',
      memo: '',
      allDay: true,
      startDate: base.startDate,
      endDate: base.endDate,
    },
  })
  expect(validateEventForm(overnight).ok).toBe(true)
  expect(
    validateEventForm({
      ...base,
      allDay: false,
      startTime: '00:00:00',
      endTime: '00:00:30',
    }).ok,
  ).toBe(true)
})
it('hydrates inclusive dates and preserves unedited fields', () => {
  const long = { ...f.event, startDate: base.startDate, endDate: '2026-12-16' }
  expect(eventToForm(long)).toMatchObject({
    startDate: base.startDate,
    endDate: long.endDate,
  })
  const e = {
    ...long,
    ...overnight,
    title: '여행',
    memo: '메모',
    endTime: '00:00:30.125',
  }
  const draft = eventToForm(e)
  expect(buildEventPatch(e, { ...draft, title: '새 제목' })).toEqual({
    title: '새 제목',
  })
  expect(buildEventPatch(e, { ...draft, memo: '' })).toEqual({ memo: '' })
  expect(buildEventPatch(e, { ...draft, startTime: '21:30' })).toEqual({
    start: { date: base.startDate, time: '21:30:00' },
  })
  expect(buildEventPatch(e, { ...draft, endTime: '00:00' })).toEqual({
    end: { date: e.endDate, time: '00:00:00' },
  })
  expect(buildEventPatch(e, { ...draft, allDay: true })).toEqual({
    start: { date: e.startDate },
    end: { date: e.endDate },
  })
  expect(buildEventPatch(e, { ...draft, endTime: '00:00:30.1250' })).toEqual({})
})
it('keeps, changes or clears a Google event color without changing the event times', () => {
  const event = { ...f.event, colorId: '11' }
  const draft = eventToForm(event)
  expect(draft.colorId).toBe('11')
  expect(buildEventPatch(event, draft)).toEqual({})
  expect(buildEventPatch(event, { ...draft, colorId: '2' })).toEqual({
    colorId: '2',
  })
  expect(buildEventPatch(event, { ...draft, colorId: undefined })).toEqual({
    colorId: null,
  })
  expect(
    buildEventPatch(
      { ...event, colorId: '123' },
      { ...draft, colorId: '123', memo: '회의' },
    ),
  ).toEqual({ memo: '회의' })
  for (const form of [base, overnight]) {
    const result = validateEventForm({ ...form, colorId: '7' })
    expect(result).toMatchObject({ ok: true, value: { colorId: '7' } })
  }
})
