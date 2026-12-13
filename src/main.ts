import './styles.css'
import { native, api, on } from './api/bridge'
import { SyncState, bannerFor, asError } from './api/syncState'
import type {
  AuthState,
  CalendarEvent,
  UpdateInfo,
  UpdateProgress,
} from './types/calendar'
import { formatLocalDate, two, shiftMonth } from './calendar/grid'
import { byId, MonthView } from './ui/monthView'
import {
  dismiss,
  dayList,
  editor,
  refreshDialog,
  dialog,
} from './ui/eventModal'
import { koreanDay } from './calendar/korean'
import { setupModal } from './ui/setupModal'
import { initializeAppearance, chooseMonth, isGridYear } from './ui/preferences'
import { bindResize } from './ui/resize'

const today = () => formatLocalDate(new Date())
const thisMonth = () => ({
  year: new Date().getFullYear(),
  month: new Date().getMonth() + 1,
})
let selected = thisMonth()
const monthKey = () => selected.year + '-' + two(selected.month)
let locked = true,
  started = false,
  authOp = 0,
  pending = false,
  notice: { text: string; kind: 'dismiss' | 'login' | 'setup' } | null = null,
  availableUpdate: UpdateInfo | null = null,
  updating = false,
  updateProgress: UpdateProgress | null = null,
  checkingUpdate = false,
  manualCheck = false,
  renderedDay = today(),
  timer: number | undefined
const monthView = new MonthView(openDate, (e) => editor(sync, e.startDate, e))
const sync = new SyncState(api, render, () => {
  dismiss()
  clearInterval(timer)
})
const banner = document.querySelector('aside')!
const action = byId('action')
function render() {
  renderedDay = today()
  refreshDialog()
  const signed = !!sync.auth.sessionId
  monthView.render(selected.year, selected.month, sync.events)
  byId('refresh').classList.toggle('spin', sync.loading)
  byId('add').disabled = signed && sync.readOnly
  const hint = sync.issue ? bannerFor(sync.issue) : null
  let text = '',
    label = '',
    handler: () => void = showSetup
  if (!native) {
    text = '브라우저 미리보기 · Windows 앱에서 로그인할 수 있습니다.'
  } else if (pending) {
    text = '브라우저에서 Google 로그인을 완료해 주세요.'
    label = '취소'
    handler = () => leave(false, false)
  } else if (updating) {
    text =
      '업데이트 다운로드 중...' +
      (updateProgress?.percent != null ? ` ${updateProgress.percent}%` : '')
  } else if (notice) {
    text = notice.text
    if (notice.kind === 'setup') {
      label = '설정'
      handler = () => {
        notice = null
        render()
        showSetup()
      }
    } else if (
      notice.kind === 'login' &&
      started &&
      sync.auth.status === 'signed_out'
    ) {
      label = '다시 로그인'
      handler = connect
    } else {
      label = '닫기'
      handler = () => {
        notice = null
        render()
      }
    }
  } else if (hint) {
    text = hint.text
    label = hint.actionLabel
    if (sync.issue?.kind === 'auth_expired') handler = connect
    else if (signed && sync.issue?.kind !== 'invalid_credentials')
      handler = refresh
  } else if (availableUpdate) {
    text = `새 버전 v${availableUpdate.version} 사용 가능`
    label = '업데이트'
    handler = () => void runUpdate()
  } else if (started && !signed) {
    text = 'Google 캘린더와 일정을 동기화하세요.'
    label =
      sync.auth.status === 'needs_credentials' ? '연결하기' : 'Google로 로그인'
    if (sync.auth.status === 'signed_out') handler = connect
  }
  banner.hidden = !text
  const span = banner.querySelector('span')!
  span.textContent = text
  span.title = text
  action.hidden = !label
  action.disabled = !label
  action.textContent = label
  action.onclick = label ? handler : null
}
function load(reason: 'timer' | 'normal' = 'normal') {
  if (sync.auth.sessionId) void sync.load(monthKey(), reason)
  else render()
}
function refresh() {
  if (sync.auth.sessionId) {
    notice = null
    load()
  } else showSetup()
}
function select(delta: number) {
  const target = delta
    ? shiftMonth(selected.year, selected.month, delta)
    : thisMonth()
  if (!isGridYear(target.year)) return
  selected = target
  load()
}
function openDate(date: string, events: CalendarEvent[]) {
  if (!sync.auth.sessionId) {
    if (pending) return
    showSetup()
    const caption = dialog.querySelector('#caption')
    if (caption) {
      caption.textContent = date.slice(5).replace('-', '월 ') + '일'
      const detail = document.createElement('p')
      detail.className = 'date-detail'
      detail.textContent = koreanDay(date).description
      caption.after(detail)
    }
    return
  }
  dayList(sync, date, events)
}
function apply(auth: AuthState) {
  pending = false
  notice =
    auth.status === 'expired' && auth.message
      ? { text: auth.message, kind: 'dismiss' }
      : null
  started = true
  sync.setAuth(auth)
  if (auth.status === 'signed_in' && auth.sessionId) {
    load()
    timer = window.setInterval(() => load('timer'), 300000)
  }
}
function showSetup() {
  if (!native || pending || dialog.dataset.saving) return
  setupModal(sync.auth, {
    connect,
    leave,
    accepted: (a, reopen = true) => {
      authOp++
      apply(a)
      if (reopen) showSetup()
    },
  })
}
async function leave(reset: boolean, reopen = true) {
  const op = ++authOp
  apply({ status: reset ? 'needs_credentials' : 'signed_out' })
  try {
    const a = await api.logout(reset)
    if (op !== authOp) return
    apply(a)
    if (reopen) showSetup()
  } catch (e) {
    if (op === authOp) {
      notice = { text: asError(e).message, kind: 'dismiss' }
      render()
    }
  }
}
async function connect() {
  if (pending || !native) return
  const op = ++authOp
  apply({ status: 'signed_out' })
  pending = true
  render()
  try {
    const a = await api.login()
    if (op === authOp) apply(a)
  } catch (e) {
    if (op === authOp) {
      pending = false
      const err = asError(e)
      notice = {
        text: err.message,
        kind: err.kind === 'invalid_credentials' ? 'setup' : 'login',
      }
      render()
    }
  }
}
function lockState(value: boolean) {
  locked = value
  document.body.classList.toggle('locked', locked)
  const lock = byId('lock')
  lock.disabled = false
  lock.title = locked ? '위치 잠금 해제' : '위치 잠금'
  lock.setAttribute('aria-pressed', String(locked))
  for (const el of document.querySelectorAll('header, #grip'))
    el.toggleAttribute('data-tauri-drag-region', !locked)
}
function warn(text: string) {
  notice = { text, kind: 'dismiss' }
  render()
}
async function checkForUpdate(manual: boolean) {
  if (!native || updating) return
  if (checkingUpdate) {
    if (manual) manualCheck = true
    return
  }
  checkingUpdate = true
  manualCheck = manual
  try {
    const prev = availableUpdate
    const info = await api.checkUpdate()
    availableUpdate = info
    if (info) {
      if (manualCheck) notice = null
      render()
    } else if (manualCheck) {
      warn('최신 버전을 사용 중입니다.')
    } else if (prev) {
      render()
    }
  } catch (e) {
    if (manualCheck) warn(asError(e).message)
  } finally {
    checkingUpdate = false
    manualCheck = false
  }
}
async function runUpdate() {
  if (!native || !availableUpdate || updating || pending || dialog.dataset.saving)
    return
  updating = true
  updateProgress = null
  render()
  try {
    await api.installUpdate()
  } catch (e) {
    updating = false
    updateProgress = null
    warn(asError(e).message)
  }
}
async function boot() {
  render()
  window.setInterval(() => {
    if (today() !== renderedDay) render()
  }, 60000)
  if (!native) return
  await Promise.all([
    on('refresh', refresh),
    on<boolean>('lock-changed', lockState),
    on('open-setup', showSetup),
    on('login', () => {
      if (
        pending ||
        dialog.dataset.saving ||
        (dialog.open && sync.auth.sessionId)
      )
        return
      if (started && ['signed_out', 'expired'].includes(sync.auth.status)) {
        void connect()
      } else showSetup()
    }),
    on<string>('warning', warn),
    on<{ retiredId: string; auth: AuthState }>(
      'auth-changed',
      ({ retiredId, auth }) => {
        if (sync.auth.sessionId === retiredId) {
          authOp++
          apply(auth)
        }
      },
    ),
    on('check-update', () => void checkForUpdate(true)),
    on<UpdateProgress>('update-progress', (p) => {
      if (updating) {
        updateProgress = p
        render()
      }
    }),
  ])
  const op = authOp
  const [prefs, auth] = await Promise.all([api.prefs(), api.auth()])
  lockState(prefs.locked)
  if (op !== authOp) return
  apply(auth)
  if (auth.status === 'needs_credentials') showSetup()
  void checkForUpdate(false)
}
byId('lock').onclick = async () => {
  try {
    lockState((await api.lock(!locked)).locked)
  } catch (e) {
    warn(asError(e).message)
  }
}
initializeAppearance()
byId('monthPicker').onclick = () =>
  chooseMonth(selected, (target) => {
    selected = target
    load()
  })
byId('account').onclick = showSetup
byId('prev').onclick = () => select(-1)
byId('next').onclick = () => select(1)
byId('today').onclick = () => select(0)
byId('refresh').onclick = refresh
byId('add').onclick = () => {
  if (!sync.auth.sessionId) {
    showSetup()
    return
  }
  editor(sync, today().startsWith(monthKey()) ? today() : monthKey() + '-01')
}
bindResize(
  () => locked,
  () => warn('창 크기를 변경할 수 없습니다.'),
)
void boot().catch(() =>
  warn('창 초기화에 실패했습니다. 트레이에서 복구해 주세요.'),
)
