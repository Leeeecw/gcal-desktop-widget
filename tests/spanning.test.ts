import { it, expect } from 'vitest'
import { buildMonthGrid } from '../src/calendar/grid'
import {
  layoutWeekEvents as layout,
  laneCapacity,
} from '../src/calendar/spanning'
import f from './fixtures/ipc.json'
const [, a, b] = buildMonthGrid(2026, 12, '').weeks
const trip = { ...f.event, startDate: '2026-12-14', endDate: '2026-12-16' }
it('clips week segments', () => {
  expect(layout(a, [f.event], 1).bars[0]).toMatchObject({
    startCol: 6,
    span: 1,
    continuesLeft: false,
    continuesRight: false,
  })
  expect(layout(b, [trip], 1).bars[0]).toMatchObject({
    startCol: 1,
    span: 3,
    lane: 0,
  })
  const wrap = { ...trip, startDate: '2026-12-11', endDate: '2026-12-15' }
  expect(layout(a, [wrap], 1).bars[0]).toMatchObject({
    startCol: 5,
    span: 2,
    continuesRight: true,
  })
  expect(layout(b, [wrap], 1).bars[0]).toMatchObject({
    startCol: 0,
    span: 3,
    continuesLeft: true,
  })
})
it.each([
  ['00:00:00', 1],
  ['00:00:00.000', 1],
  ['00:00:00.001', 2],
  ['00:00:30', 2],
  ['02:00:00', 2],
] as const)('preserves %s', (endTime, span) => {
  const event = {
    ...trip,
    allDay: false,
    startTime: '22:00:00',
    endDate: '2026-12-15',
    endTime,
  }
  expect(layout(b, [event], 1).bars[0].span).toBe(span)
  expect(event.endDate).toBe('2026-12-15')
  expect(
    layout(b, [{ ...event, startDate: '2026-12-12', endDate: '2026-12-13' }], 0)
      .overflowByCol[0],
  ).toBe(span - 1)
})
it('packs longest first and counts every hidden segment on each day', () => {
  const single = { ...trip, endDate: trip.startDate, id: '0' }
  for (const [n, h] of [37, 38, 54, 70].entries()) {
    expect(laneCapacity(h, 22, 16)).toBe(n)
    const l = layout(
      b,
      [single, trip, { ...trip, id: '2' }, { ...trip, id: '3' }],
      n,
    )
    expect(l.bars.map((e) => e.lane)).toEqual([0, 1, 2].slice(0, n))
    expect(l.overflowByCol.slice(1, 4)).toEqual([4 - n, 3 - n, 3 - n])
  }
})
