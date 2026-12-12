import { api } from '../api/bridge'
import { SyncState, asError } from '../api/syncState'
import {
  eventToForm,
  createDefaultForm,
  validateEventForm,
  buildEventPatch,
} from '../calendar/eventForm'
import type { CalendarEvent, EventInput } from '../types/calendar'
import { byId, titleFor } from './monthView'

export const dialog = document.querySelector('dialog')!
export function dismiss() {
  dialog.close()
  dialog.replaceChildren()
}
dialog.addEventListener('cancel', (e) => {
  e.preventDefault()
  dismiss()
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
  const caption = document.createElement('h2')
  caption.id = 'caption'
  caption.textContent =
    date.slice(5).replace('-', '월 ') + '일 · 일정 ' + events.length + '개'
  dialog.append(caption)
  for (const event of events) {
    const row = document.createElement('button')
    row.className = 'entry'
    row.textContent = titleFor(event)
    row.onclick = () => editor(sync, date, event)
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
  dialog.showModal()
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
  for (const key of Object.keys(original) as (keyof EventInput)[]) {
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
  field('startDate').onchange = () => {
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
  async function submit(send: () => Promise<unknown>) {
    if (busy || readOnly || sync.auth.sessionId !== id) return
    busy = true
    remove.disabled = save.disabled = true
    try {
      if ((await sync.write(send)) && form.isConnected) dismiss()
    } catch (e) {
      if (form.isConnected) info.textContent = asError(e).message
    } finally {
      busy = false
      remove.disabled = save.disabled = false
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
}
