import type {
  AuthState,
  ViewRequest,
  CalendarEvent,
  ApiErrorPayload,
} from '../types/calendar'
import { two } from '../calendar/grid'
export function formatLocalTzOffset(d: Date) {
  const min = -d.getTimezoneOffset(),
    v = Math.abs(min)
  return (min < 0 ? '-' : '+') + two(Math.floor(v / 60)) + ':' + two(v % 60)
}
export function localBoundary(date: string) {
  const d = new Date(date + 'T00:00:00')
  return date + 'T00:00:00' + formatLocalTzOffset(d)
}
export function asError(e: unknown): ApiErrorPayload {
  if (e && typeof e === 'object' && 'kind' in e) return e as ApiErrorPayload
  return {
    kind: 'api_error',
    message: '요청을 처리하지 못했습니다. 다시 시도해 주세요.',
  }
}
export function bannerFor(e: ApiErrorPayload) {
  switch (e.kind) {
    case 'auth_expired':
      return {
        text: '로그인이 만료되었습니다 (7일 테스트 제한 또는 권한 취소).',
        actionLabel: '다시 로그인',
      }
    case 'rate_limited':
      return {
        text: '요청 한도를 초과했습니다. 잠시 후 다시 시도해 주세요.',
        actionLabel: '재시도',
      }
    case 'offline':
      return {
        text: '오프라인 · 저장한 일정을 읽기 전용으로 표시합니다.',
        actionLabel: '재시도',
      }
    case 'invalid_credentials':
      return { text: e.message, actionLabel: '설정' }
    default:
      return { text: e.message, actionLabel: '재시도' }
  }
}
interface Reader {
  cache(view: ViewRequest): Promise<CalendarEvent[] | null>
  live(view: ViewRequest): Promise<CalendarEvent[]>
}
export function isCurrentView(a: ViewRequest | null, b: ViewRequest) {
  return (
    !!a &&
    a.sessionId === b.sessionId &&
    a.requestId === b.requestId &&
    a.monthKey === b.monthKey
  )
}
export class SyncState {
  auth: AuthState = { status: 'signed_out' }
  events: CalendarEvent[] = []
  loading = false
  readOnly = true
  issue: ApiErrorPayload | null = null
  month = ''
  private view: ViewRequest | null = null
  private counter = 0
  private version = 0
  constructor(
    private api: Reader,
    private changed: () => void,
    private reset: () => void,
  ) {}
  setAuth(auth: AuthState) {
    this.version++
    this.view = null
    this.auth = auth
    this.events = []
    this.loading = false
    this.readOnly = true
    this.counter = auth.lastRequestId ?? 0
    this.month = ''
    this.issue =
      auth.status === 'expired'
        ? { kind: 'auth_expired', message: '' }
        : auth.message
          ? { kind: 'api_error', message: auth.message }
          : null
    this.reset()
    this.changed()
  }
  async load(
    monthKey: string,
    reason: 'timer' | 'normal' | 'write' = 'normal',
  ) {
    const { sessionId, status } = this.auth
    if (status !== 'signed_in' || !sessionId) return
    if (reason === 'timer' && monthKey === this.month && this.loading) return
    const fresh = this.month !== monthKey
    if (fresh) {
      this.events = []
      this.issue = null
      this.readOnly = true
    }
    this.month = monthKey
    const v = { sessionId, requestId: ++this.counter, monthKey }
    this.view = v
    this.loading = true
    this.changed()
    const current = () => isCurrentView(this.view, v)
    let liveApplied = false
    if (fresh && reason !== 'write')
      void this.api
        .cache(v)
        .then((events) => {
          if (events && current() && !liveApplied) {
            this.events = events
            this.changed()
          }
        })
        .catch(() => {})
    try {
      const events = await this.api.live(v)
      if (!current()) return
      liveApplied = true
      this.events = events
      this.issue = null
      this.readOnly = false
    } catch (e) {
      if (!current()) return
      this.issue = asError(e)
      this.readOnly = true
      if (this.issue.kind === 'auth_expired')
        this.setAuth({ status: 'expired' })
    } finally {
      if (current()) {
        this.loading = false
        this.changed()
      }
    }
  }
  async write(send: (sessionId: string) => Promise<unknown>) {
    const id = this.auth.sessionId,
      version = this.version
    if (!id || this.readOnly) return false
    this.view = null
    if (this.loading) {
      this.loading = false
      this.changed()
    }
    try {
      await send(id)
    } catch (e) {
      if (this.version !== version) return false
      const err = asError(e)
      if (err.kind === 'auth_expired') {
        this.setAuth({ status: 'expired' })
        return false
      }
      if (err.kind === 'offline' || err.kind === 'rate_limited') {
        this.issue = err
        this.readOnly = true
        this.changed()
      }
      throw err
    }
    if (this.version !== version) return false
    this.events = []
    this.readOnly = true
    void this.load(this.month, 'write')
    return true
  }
}
