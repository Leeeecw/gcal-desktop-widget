export type AuthStatus =
  | 'needs_credentials'
  | 'signed_out'
  | 'signed_in'
  | 'expired'
export type AppErrorKind =
  | 'auth_expired'
  | 'offline'
  | 'rate_limited'
  | 'invalid_credentials'
  | 'api_error'

export interface CalendarEvent {
  id: string
  title: string
  allDay: boolean
  startDate: string
  endDate: string
  startTime?: string
  endTime?: string
  memo: string
  colorId?: string
  isRecurringInstance: boolean
  htmlLink?: string
}

export interface EventInput {
  title: string
  allDay: boolean
  startDate: string
  endDate: string
  startTime?: string
  endTime?: string
  memo: string
  colorId?: string
}

export interface EventEndpoint {
  date: string
  time?: string
}

export interface EventPatch {
  title?: string
  memo?: string
  colorId?: string | null
  start?: EventEndpoint
  end?: EventEndpoint
}

export interface AuthState {
  status: AuthStatus
  sessionId?: string
  lastRequestId?: number
  message?: string
}

export interface ViewRequest {
  sessionId: string
  monthKey: string
  requestId: number
}

export interface WindowPrefs {
  x: number
  y: number
  width: number
  height: number
  locked: boolean
}

export interface ApiErrorPayload {
  kind: AppErrorKind
  message: string
}

export interface UpdateInfo {
  version: string
  currentVersion: string
  notes?: string
}

export interface UpdateProgress {
  downloaded: number
  total?: number
  percent?: number
}
