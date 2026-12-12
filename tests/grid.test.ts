import { it, expect } from 'vitest'
import { buildMonthGrid, shiftMonth } from '../src/calendar/grid'
it('builds five or six full Sunday weeks including adjacent months', () => {
  const g = buildMonthGrid(2026, 12, '2026-12-12')
  expect([g.rangeStart, g.rangeEndExclusive, g.weeks.length]).toEqual([
    '2026-11-29',
    '2027-01-03',
    5,
  ])
  expect(g.weeks[1][6].isToday).toBe(true)
  expect(g.weeks[4][6].dateStr).toBe('2027-01-02')
  expect(buildMonthGrid(2026, 8, '').weeks).toHaveLength(6)
  expect(
    buildMonthGrid(2024, 2, '')
      .weeks.flat()
      .some((d) => d.dateStr === '2024-02-29'),
  ).toBe(true)
  expect(shiftMonth(2026, 12, 1)).toEqual({ year: 2027, month: 1 })
  expect(shiftMonth(2026, 1, -1)).toEqual({ year: 2025, month: 12 })
})
