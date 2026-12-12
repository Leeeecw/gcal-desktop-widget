import KoreanLunarCalendar from 'korean-lunar-calendar'
import { addDays, two } from './grid'

const calendar = new KoreanLunarCalendar()
const years = new Map<number, Map<string, string>>()

// These nationwide days are announced individually, not recurrences.
const special: Record<string, string> = {
  '2000-04-13': '국회의원선거',
  '2002-06-13': '지방선거',
  '2002-07-01': '임시공휴일',
  '2002-12-19': '대통령선거',
  '2004-04-15': '국회의원선거',
  '2006-05-31': '지방선거',
  '2007-12-19': '대통령선거',
  '2008-04-09': '국회의원선거',
  '2010-06-02': '지방선거',
  '2012-04-11': '국회의원선거',
  '2012-12-19': '대통령선거',
  '2014-06-04': '지방선거',
  '2015-08-14': '임시공휴일',
  '2016-04-13': '국회의원선거',
  '2016-05-06': '임시공휴일',
  '2017-05-09': '대통령선거',
  '2017-10-02': '임시공휴일',
  '2018-06-13': '지방선거',
  '2020-04-15': '국회의원선거',
  '2020-08-17': '임시공휴일',
  '2022-03-09': '대통령선거',
  '2022-06-01': '지방선거',
  '2023-10-02': '임시공휴일',
  '2024-04-10': '국회의원선거',
  '2024-10-01': '임시공휴일',
  '2025-01-27': '임시공휴일',
  '2025-06-03': '대통령선거',
  '2026-06-03': '지방선거',
}

function weekday(date: string) {
  return new Date(date + 'T00:00:00Z').getUTCDay()
}

// 관공서의 공휴일에 관한 규정, articles 2–3. Resolve the original days
// first so a substitute never occupies another holiday or a weekend.
function holidays(year: number) {
  const dates = new Map<string, string>()
  const substitutes = new Set<string>()
  if (year < 2000 || year > 2050) return dates
  function put(
    date: string,
    name: string,
    rule: 'weekend' | 'sunday' | 'none',
  ) {
    const prior = dates.get(date)
    dates.set(date, prior ? prior + ' · ' + name : name)
    const dow = weekday(date)
    if (
      rule !== 'none' &&
      (dow === 0 || (dow === 6 && rule === 'weekend') || (prior && dow !== 6))
    )
      substitutes.add(date)
  }
  function fixed(md: string, name: string, substituteFrom = Infinity) {
    put(year + '-' + md, name, year >= substituteFrom ? 'weekend' : 'none')
  }
  fixed('01-01', '신정')
  fixed('03-01', '삼일절', 2022)
  if (year <= 2005) fixed('04-05', '식목일')
  if (year >= 2026) fixed('05-01', '노동절', 2026)
  fixed('05-05', '어린이날', 2014)
  fixed('06-06', '현충일')
  if (year <= 2007 || year >= 2026) fixed('07-17', '제헌절', 2026)
  fixed('08-15', '광복절', 2021)
  fixed('10-03', '개천절', 2021)
  if (year >= 2013) fixed('10-09', '한글날', 2021)
  fixed('12-25', '성탄절', 2023)
  for (const [date, name] of Object.entries(special)) {
    if (date.startsWith(year + '-')) put(date, name, 'none')
  }
  for (const [month, day, name] of [
    [1, 1, '설날'],
    [4, 8, '부처님오신날'],
    [8, 15, '추석'],
  ] as const) {
    if (!calendar.setLunarDate(year, month, day, false)) continue
    const solar = calendar.getSolarCalendar()
    const date = [solar.year, two(solar.month), two(solar.day)].join('-')
    if (month === 4) {
      put(date, name, year >= 2023 ? 'weekend' : 'none')
      continue
    }
    for (const delta of [-1, 0, 1]) {
      put(
        addDays(date, delta),
        delta === 0 ? name : name + ' 연휴',
        year >= 2014 ? 'sunday' : 'none',
      )
    }
  }
  for (const original of [...substitutes].sort()) {
    let date = original
    do {
      date = addDays(date, 1)
    } while (weekday(date) === 0 || weekday(date) === 6 || dates.has(date))
    dates.set(
      date,
      '대체공휴일 (' + dates.get(original)!.replace(' 연휴', '') + ')',
    )
  }
  return dates
}

// Convert the displayed civil date, independent of the computer's time zone.
export function koreanDay(date: string) {
  const [year, month, day] = date.split('-').map(Number)
  let lunar = ''
  if (calendar.setSolarDate(year, month, day)) {
    const value = calendar.getLunarCalendar()
    lunar = (value.intercalation ? '윤' : '') + value.month + '.' + value.day
  }
  if (!years.has(year)) years.set(year, holidays(year))
  const holiday = years.get(year)!.get(date) ?? ''
  const description = [lunar && '음력 ' + lunar, holiday]
    .filter(Boolean)
    .join(' · ')
  return { lunar, holiday, description }
}
