import { invoke, isTauri } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { open } from '@tauri-apps/plugin-dialog'
import { openUrl } from '@tauri-apps/plugin-opener'
import type {
  AuthState,
  CalendarEvent,
  ViewRequest,
  WindowPrefs,
  EventPatch,
  EventInput,
  UpdateInfo,
} from '../types/calendar'
import { buildMonthGrid } from '../calendar/grid'
import { localBoundary } from './syncState'
export const native = isTauri()
export const api = {
  auth: () => invoke<AuthState>('get_auth_status'),
  prefs: () => invoke<WindowPrefs>('get_window_prefs'),
  lock: (locked: boolean) =>
    invoke<WindowPrefs>('set_window_locked', { locked }),
  login: () => invoke<AuthState>('start_oauth_login'),
  logout: (clearClient = false) =>
    invoke<AuthState>('sign_out', { clearClient }),
  importFile: (path: string) =>
    invoke<AuthState>('import_client_secret_file', { path }),
  pick: () =>
    open({
      multiple: false,
      filters: [{ name: 'Google OAuth', extensions: ['json'] }],
    }),
  save: (clientId: string, clientSecret: string) =>
    invoke<AuthState>('save_client_credentials', { clientId, clientSecret }),
  cache: (view: ViewRequest) =>
    invoke<CalendarEvent[] | null>('get_cached_events', { view }),
  live: (view: ViewRequest) => {
    const [year, month] = view.monthKey.split('-').map(Number)
    const g = buildMonthGrid(year, month, '')
    return invoke<CalendarEvent[]>('list_events', {
      view,
      timeMin: localBoundary(g.rangeStart),
      timeMax: localBoundary(g.rangeEndExclusive),
    })
  },
  add: (sessionId: string, input: EventInput) =>
    invoke<CalendarEvent>('create_event', { sessionId, input }),
  edit: (sessionId: string, eventId: string, patch: EventPatch) =>
    invoke<CalendarEvent>('update_event', { sessionId, eventId, patch }),
  remove: (sessionId: string, eventId: string) =>
    invoke<void>('delete_event', { sessionId, eventId }),
  checkUpdate: () => invoke<UpdateInfo | null>('check_update'),
  installUpdate: () => invoke<void>('install_update'),
  series: (link: string) => {
    const url = new URL(link)
    if (
      url.protocol !== 'https:' ||
      !(
        url.hostname === 'calendar.google.com' ||
        (url.hostname === 'www.google.com' &&
          url.pathname.startsWith('/calendar/'))
      )
    )
      throw Error()
    return openUrl(url.href)
  },
}
export function on<T>(name: string, fn: (payload: T) => void) {
  return listen<T>('widget://' + name, (event) => fn(event.payload))
}
