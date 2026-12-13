import { api } from '../api/bridge'
import { asError } from '../api/syncState'
import type { AuthState } from '../types/calendar'
import { template, dialog } from './eventModal'
import { byId } from './monthView'
interface Actions {
  connect: () => void
  leave: (reset: boolean) => void
  accepted: (auth: AuthState, reopen?: boolean) => void
}
export function setupModal(auth: AuthState, actions: Actions) {
  template('setup')
  const connected = auth.status === 'signed_in'
  const ready = auth.status !== 'needs_credentials'
  const login = byId('login'),
    info = byId('info'),
    forget = byId('forget')
  const form = dialog.querySelector('form')!
  const client = dialog.querySelector<HTMLElement>('.client')!
  client.hidden = ready
  login.hidden = !ready
  if (connected) {
    byId('caption').textContent = 'Google 캘린더 연결됨'
    login.textContent = '로그아웃'
    login.onclick = () => actions.leave(false)
  } else login.onclick = actions.connect
  forget.hidden = !ready
  forget.onclick = () => {
    if (forget.textContent === '초기화 확인') {
      actions.leave(true)
      return
    }
    info.textContent = '이 PC에 저장된 로그인과 클라이언트 정보를 삭제할까요?'
    forget.textContent = '초기화 확인'
  }
  if (ready && !connected)
    info.textContent = '저장된 인증 정보로 로그인할 수 있습니다.'
  if (auth.message) info.textContent = auth.message
  let busy = false
  const cancel = byId('cancel'),
    pick = byId('pick'),
    saveBtn = form.querySelector<HTMLButtonElement>('button[type="submit"]')!
  const setBusy = (value: boolean) => {
    busy = value
    if (value) dialog.dataset.saving = 'true'
    else delete dialog.dataset.saving
    pick.disabled =
      saveBtn.disabled =
      cancel.disabled =
      forget.disabled =
      login.disabled =
        value
    for (const el of form.querySelectorAll<HTMLInputElement>('input'))
      el.disabled = value
  }
  async function submit(fn: () => Promise<AuthState | undefined>) {
    if (busy) return
    setBusy(true)
    let accepted: AuthState | undefined
    try {
      accepted = await fn()
    } catch (e) {
      if (form.isConnected) info.textContent = asError(e).message
    } finally {
      if (form.isConnected) setBusy(false)
      else delete dialog.dataset.saving
    }
    if (accepted) actions.accepted(accepted, form.isConnected)
  }
  pick.onclick = () =>
    void submit(async () => {
      const path = await api.pick()
      if (typeof path === 'string' && form.isConnected)
        return api.importFile(path)
    })
  form.onsubmit = (e) => {
    e.preventDefault()
    const val = (id: string) =>
      (document.getElementById(id) as HTMLInputElement).value
    void submit(() => api.save(val('client'), val('secret')))
  }
  dialog.showModal()
}
