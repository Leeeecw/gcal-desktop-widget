import { eventColors, eventColor } from '../calendar/colors'
import { koreanDay } from '../calendar/korean'
import { api } from '../api/bridge'
import { SyncState, asError } from '../api/syncState'
import {
  eventToForm,
  createDefaultForm,
  validateEventForm,
  buildEventPatch,
} from '../calendar/eventForm'
import type { CalendarEvent, EventInput } from '../types/calendar'
import { byId, calendarButton, titleFor, eventsOn } from './monthView'

export const dialog = document.querySelector('dialog')!
let repaint: (() => void) | undefined
export function refreshDialog() {
  if (dialog.open) repaint?.()
}
export function dismiss() {
  repaint = undefined
  delete dialog.dataset.saving
  dialog.close()
  dialog.replaceChildren()
}
dialog.addEventListener('cancel', (e) => {
  e.preventDefault()
  if (!dialog.dataset.saving) dismiss()
})
export function template(id: string) {
  dismiss()
  const t = document.getElementById(id) as HTMLTemplateElement
  dialog.append(t.content.cloneNode(true))
  byId('cancel').onclick = dismiss
}
export function dayList(
  sync: SyncState,
  date: string,
  events: CalendarEvent[],
) {
  if (!events.length && !sync.readOnly) {
    editor(sync, date)
    return
  }
  dismiss()
  const paint = () => {
    const current = eventsOn(sync.events, date)
    dialog.replaceChildren()
    const caption = document.createElement('h2')
    caption.id = 'caption'
    caption.textContent =
      date.slice(5).replace('-', '월 ') + '일 · 일정 ' + current.length + '개'
    const detail = document.createElement('p')
    detail.className = 'date-detail'
    detail.textContent = koreanDay(date).description
    dialog.append(caption, detail)
    for (const event of current) {
      const title = titleFor(event)
      const row = calendarButton('entry', title, title, () => {
        const latest = eventsOn(sync.events, date).find(
          (e) => e.id === event.id,
        )
        if (latest) editor(sync, date, latest)
        else paint()
      })
      row.style.setProperty('--event', eventColor(event.colorId))
      dialog.append(row)
    }
    const foot = document.createElement('footer'),
      close = document.createElement('button'),
      add = document.createElement('button')
    close.textContent = '닫기'
    close.onclick = dismiss
    add.textContent = '일정 추가'
    add.className = 'primary'
    add.disabled = sync.readOnly
    add.onclick = () => editor(sync, date)
    foot.append(close, add)
    dialog.append(foot)
  }
  repaint = paint
  paint()
  dialog.showModal()
  dialog.scrollTop = 0
}
function colorChoices(palette: HTMLFieldSetElement, current = '') {
  const label = palette.querySelector('legend span')!
  const choices = [...eventColors]
  // Retain an unfamiliar Google ID if only the title, dates or notes are edited.
  if (!choices.some((c) => c.id === current)) {
    choices.push({ id: current, name: '기존 색상', hex: eventColor(current) })
  }
  for (const { id, name, hex } of choices) {
    const swatch = document.createElement('input')
    swatch.type = 'radio'
    swatch.name = 'colorId'
    swatch.value = id
    swatch.title = name
    swatch.setAttribute('aria-label', name)
    swatch.style.setProperty('--event', hex)
    swatch.checked = id === current
    if (swatch.checked) label.textContent = name
    swatch.onchange = () => {
      label.textContent = name
    }
    palette.append(swatch)
  }
}
export function editor(sync: SyncState, date: string, event?: CalendarEvent) {
  const id = sync.auth.sessionId
  const readOnly = sync.readOnly
  if (!id || (!event && readOnly)) return
  template('editor')
  const form = dialog.querySelector('form')!,
    info = byId('info'),
    remove = byId('delete'),
    save = byId('save')
  const field = (key: keyof EventInput) =>
    form.elements.namedItem(key) as HTMLInputElement
  const original = event ? eventToForm(event) : createDefaultForm(date)
  const palette = form.querySelector('fieldset')!
  colorChoices(palette, original.colorId)
  const fields = (Object.keys(original) as (keyof EventInput)[]).filter(
    (key) => key !== 'colorId',
  )
  for (const key of fields) {
    if (key === 'allDay') field(key).checked = original.allDay
    else field(key).value = original[key] ?? ''
    field(key).disabled = readOnly
  }
  byId('caption').textContent = readOnly
    ? '일정 보기'
    : event
      ? '일정 수정'
      : '새 일정'
  const toggle = () => {
    byId('times').hidden = field('allDay').checked
  }
  field('allDay').onchange = toggle
  toggle()
  const detail = document.createElement('p')
  detail.className = 'date-detail'
  form.querySelector('.row')!.after(detail)
  const showDate = () => {
    const start = field('startDate').value
    detail.textContent = start ? koreanDay(start).description : ''
  }
  showDate()
  field('startDate').onchange = () => {
    showDate()
    if (!event && field('endDate').value < field('startDate').value)
      field('endDate').value = field('startDate').value
  }
  remove.hidden = !event || readOnly
  save.hidden = readOnly
  if (readOnly) {
    info.textContent = '읽기 전용 · 새로고침 후 수정할 수 있습니다.'
    byId('cancel').textContent = '닫기'
  }
  if (event?.isRecurringInstance) {
    byId('repeat').hidden = false
    byId('series').hidden = !event.htmlLink
    byId('series').onclick = async () => {
      try {
        await api.series(event.htmlLink!)
      } catch {
        info.textContent = '캘린더 링크를 열지 못했습니다.'
      }
    }
  }
  let busy = false,
    confirm = false
  const retry = document.createElement('button')
  retry.type = 'button'
  retry.textContent = '다시 동기화'
  retry.onclick = () => void sync.load(sync.month)
  info.after(retry)
  const cancel = byId('cancel')
  function controls() {
    if (!form.isConnected) return
    const blocked = busy || readOnly || sync.readOnly
    palette.disabled = blocked
    for (const key of fields) field(key).disabled = blocked
    remove.disabled = save.disabled = blocked
    cancel.disabled = busy
    if (busy) dialog.dataset.saving = 'true'
    else delete dialog.dataset.saving
    retry.hidden = readOnly || busy || !sync.readOnly
    retry.disabled = sync.loading
    if (!busy && !readOnly && sync.readOnly) {
      info.textContent =
        '연결을 확인한 다음 다시 동기화하세요. 입력한 내용은 유지됩니다.'
      info.dataset.connection = 'true'
    } else if (!sync.readOnly && info.dataset.connection) {
      info.textContent = ''
      delete info.dataset.connection
    }
  }
  repaint = controls
  controls()
  async function submit(send: () => Promise<unknown>) {
    if (busy || readOnly || sync.readOnly || sync.auth.sessionId !== id) return
    busy = true
    controls()
    try {
      if ((await sync.write(send)) && form.isConnected) dismiss()
    } catch (e) {
      if (form.isConnected) info.textContent = asError(e).message
    } finally {
      busy = false
      controls()
    }
  }
  remove.onclick = () => {
    if (!event) return
    if (!confirm) {
      confirm = true
      remove.textContent = '삭제 확인'
      info.textContent = '이 일정을 삭제할까요?'
      return
    }
    void submit(() => api.remove(id, event.id))
  }
  form.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && e.isComposing) e.stopPropagation()
  })
  form.onsubmit = (e) => {
    e.preventDefault()
    const result = validateEventForm({
      title: field('title').value,
      colorId:
        (form.elements.namedItem('colorId') as RadioNodeList).value ||
        undefined,
      memo: field('memo').value,
      allDay: field('allDay').checked,
      startDate: field('startDate').value,
      endDate: field('endDate').value,
      startTime: field('startTime').value,
      endTime: field('endTime').value,
    })
    if (!result.ok) {
      info.textContent = result.error
      return
    }
    if (event) {
      const patch = buildEventPatch(event, result.value)
      if (!Object.keys(patch).length) {
        dismiss()
        return
      }
      void submit(() => api.edit(id, event.id, patch))
    } else void submit(() => api.add(id, result.value))
  }
  dialog.showModal()
  dialog.scrollTop = 0
}
