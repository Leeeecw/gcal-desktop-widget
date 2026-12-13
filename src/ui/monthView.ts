import { eventColor } from '../calendar/colors'
import { koreanDay } from '../calendar/korean'
import { buildMonthGrid, formatLocalDate } from '../calendar/grid'
import {
  computeEffectiveEndDate,
  laneCapacity,
  layoutWeekEvents,
} from '../calendar/spanning'
import type { CalendarEvent } from '../types/calendar'
export const byId = (id: string) =>
  document.getElementById(id) as HTMLButtonElement
export function calendarButton(
  cls: string,
  text: string,
  label: string,
  open: () => void,
) {
  const b = document.createElement('button')
  b.className = cls
  b.textContent = text
  b.title = label + ' · 더블클릭으로 열기'
  b.setAttribute('aria-label', label)
  b.ondblclick = open
  b.onkeydown = (e) => {
    if (e.key !== 'Enter' && e.key !== ' ') return
    e.preventDefault()
    if (!e.repeat) open()
  }
  return b
}
export const titleFor = (e: CalendarEvent) =>
  (e.allDay ? '종일' : e.startTime?.slice(0, 5)) +
  ' · ' +
  (e.title || '(제목 없음)')
export function eventsOn(events: CalendarEvent[], date: string) {
  return events
    .filter((e) => e.startDate <= date && computeEffectiveEndDate(e) >= date)
    .sort(
      (a, b) =>
        Number(b.allDay) - Number(a.allDay) ||
        (a.startTime ?? '').localeCompare(b.startTime ?? ''),
    )
}
export class MonthView {
  private host = document.querySelector<HTMLElement>('#grid')!
  private frame = 0
  private lanes = ''
  private rendered = ''
  private lastEvents: CalendarEvent[] | null = null
  private lastSnapshot = ''
  private paint: (lanes: number[]) => void = () => {}
  constructor(
    private openDay: (date: string, events: CalendarEvent[]) => void,
    private edit: (e: CalendarEvent) => void,
  ) {
    new ResizeObserver(() => this.measure()).observe(this.host)
    document.fonts.ready.then(() => this.measure())
  }
  private measure() {
    cancelAnimationFrame(this.frame)
    this.frame = requestAnimationFrame(() => {
      const rows = Array.from(this.host.querySelectorAll('.week'))
      if (!rows.length) return
      const capacities = rows.map((row) => {
        const style = getComputedStyle(row)
        return laneCapacity(
          row.getBoundingClientRect().height,
          parseFloat(style.getPropertyValue('--reserved')),
          parseFloat(style.getPropertyValue('--pitch')),
        )
      })
      const key = capacities.join(',')
      if (this.lanes !== key) {
        this.lanes = key
        this.paint(capacities)
      }
    })
  }
  render(year: number, month: number, events: CalendarEvent[]) {
    const todayStr = formatLocalDate(new Date())
    const key = year + '-' + month + ':' + todayStr
    if (this.rendered === key && this.lastEvents === events) return
    const snapshot = JSON.stringify(events)
    if (this.rendered === key && this.lastSnapshot === snapshot) {
      this.lastEvents = events
      return
    }
    this.rendered = key
    this.lastEvents = events
    this.lastSnapshot = snapshot
    const grid = buildMonthGrid(year, month, todayStr)
    byId('monthPicker').textContent = year + '년 ' + month + '월'
    this.host.style.gridTemplateRows =
      'repeat(' + grid.weeks.length + ',minmax(var(--reserved),1fr))'
    this.host.replaceChildren()
    const rows = grid.weeks.map((days) => {
      const row = document.createElement('section')
      row.className = 'week'
      const badges = days.map((d) => {
        const { lunar, holiday, description } = koreanDay(d.dateStr)
        const label = [d.dateStr, description].filter(Boolean).join(' · ')
        const cell = calendarButton(
          'cell' +
            (d.isCurrentMonth ? '' : ' muted') +
            (d.isToday ? ' now' : ''),
          '',
          label,
          () => this.openDay(d.dateStr, eventsOn(events, d.dateStr)),
        )
        cell.dataset.date = d.dateStr
        const num = document.createElement('span')
        num.textContent = String(d.day)
        const badge = document.createElement('small')
        const moon = document.createElement('span')
        moon.className = 'lunar'
        moon.textContent = lunar
        num.className = 'day-number'
        cell.append(num, moon, badge)
        if (holiday) {
          row.classList.add('holiday-week')
          cell.classList.add('holiday')
          const name = document.createElement('span')
          name.className = 'holiday-name'
          name.textContent = holiday.replace(/ \(.+\)$/, '')
          cell.append(name)
        }
        row.append(cell)
        return { badge, cell, label }
      })
      this.host.append(row)
      return { days, row, badges }
    })
    this.paint = (capacities) => {
      for (const [index, { days, row, badges }] of rows.entries()) {
        const lanes = capacities[index]
        row.style.gridTemplateRows =
          'var(--reserved) ' + 'var(--pitch) '.repeat(lanes) + 'minmax(0,1fr)'
        row.querySelectorAll('.bar').forEach((b) => b.remove())
        const { bars, overflowByCol } = layoutWeekEvents(days, events, lanes)
        badges.forEach(({ badge, cell, label }, i) => {
          const n = overflowByCol[i]
          badge.textContent = n ? '+' + n : ''
          cell.setAttribute(
            'aria-label',
            label + (n ? ' 외 ' + n + '개 일정 보기' : ''),
          )
        })
        for (const b of bars) {
          const e = b.event
          const label = titleFor(e)
          const el = calendarButton(
            'bar' +
              (b.continuesLeft ? ' from' : '') +
              (b.continuesRight ? ' into' : ''),
            (e.allDay || b.continuesLeft
              ? ''
              : e.startTime?.slice(0, 5) + ' ') + (e.title || '(제목 없음)'),
            label,
            () => this.edit(e),
          )
          el.style.setProperty('--event', eventColor(e.colorId))
          el.style.gridColumn = b.startCol + 1 + ' / span ' + b.span
          el.style.gridRow = String(2 + b.lane)
          row.append(el)
        }
      }
    }
    this.lanes = ''
    this.measure()
  }
}
