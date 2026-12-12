import { expect, it } from 'vitest'
import { koreanDay } from '../src/calendar/korean'

it('matches Korean lunar dates and distinguishes the intercalary month', () => {
  expect(koreanDay('2025-07-25').lunar).toBe('윤6.1')
  expect(koreanDay('2026-02-17').lunar).toBe('1.1')
  expect(koreanDay('2026-09-25').lunar).toBe('8.15')
  expect(koreanDay('2027-02-07').lunar).toBe('1.1')
  expect(koreanDay('2027-09-15').lunar).toBe('8.15')
  expect(koreanDay('2051-01-02').lunar).toBe('')
})

it('keeps statutory holidays, elections and one-off holidays in their own years', () => {
  for (const [date, name] of [
    ['2025-01-27', '임시공휴일'],
    ['2025-06-03', '대통령선거'],
    ['2026-05-01', '노동절'],
    ['2026-06-03', '지방선거'],
    ['2026-07-17', '제헌절'],
    ['2026-09-24', '추석 연휴'],
    ['2026-09-25', '추석'],
    ['2026-09-26', '추석 연휴'],
    ['2026-12-25', '성탄절'],
    ['2027-02-06', '설날 연휴'],
    ['2027-02-07', '설날'],
    ['2027-02-08', '설날 연휴'],
    ['2027-05-13', '부처님오신날'],
    ['2027-09-15', '추석'],
  ])
    expect(koreanDay(date).holiday, date).toBe(name)
  for (const day of ['2025-05-01', '2025-07-17', '2026-01-27', '2027-06-03'])
    expect(koreanDay(day).holiday).toBe('')
})

it('observes substitute rules, including holidays that coincide on one weekday', () => {
  expect(koreanDay('2025-05-05').holiday).toBe('어린이날 · 부처님오신날')
  for (const date of [
    '2025-05-06',
    '2025-10-08',
    '2026-03-02',
    '2026-05-25',
    '2026-08-17',
    '2026-10-05',
    '2027-02-09',
    '2027-05-03',
    '2027-07-19',
    '2027-08-16',
    '2027-10-04',
    '2027-10-11',
    '2027-12-27',
  ])
    expect(koreanDay(date).holiday, date).toMatch(/^대체공휴일/)
  for (const date of [
    '2025-05-07',
    '2026-06-08',
    '2026-09-28',
    '2027-06-07',
    '2028-01-03',
  ])
    expect(koreanDay(date).holiday, date).toBe('')
})
