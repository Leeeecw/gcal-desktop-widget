import { byId } from './monthView'
import { dialog, dismiss, template } from './eventModal'

type Month = { year: number; month: number }
// Grid dates and adjoining days are serialized with four-digit years.
export const isGridYear = (year: number) =>
  Number.isInteger(year) && year >= 1001 && year <= 9998

export function chooseMonth(selected: Month, select: (next: Month) => void) {
  template('month-select')
  const year = dialog.querySelector<HTMLInputElement>('#year')!
  const displayed = () => year.valueAsNumber
  year.valueAsNumber = selected.year
  function pick(target: Month) {
    dismiss()
    select(target)
  }
  const months = Array.from({ length: 12 }, (_, i) => {
    const month = i + 1
    const button = document.createElement('button')
    button.dataset.month = String(month)
    button.textContent = month + '월'
    button.onclick = () => {
      if (year.reportValidity() && isGridYear(displayed()))
        pick({ year: displayed(), month })
    }
    byId('months').append(button)
    return button
  })
  const paint = () => {
    const y = displayed()
    byId('prevYear').disabled = !isGridYear(y - 1)
    byId('nextYear').disabled = !isGridYear(y + 1)
    months.forEach((b, i) => {
      const active = y === selected.year && i + 1 === selected.month
      b.classList.toggle('primary', active)
      b.setAttribute('aria-pressed', String(active))
    })
  }
  year.oninput = paint
  byId('prevYear').onclick = () => {
    year.stepDown()
    paint()
  }
  byId('nextYear').onclick = () => {
    year.stepUp()
    paint()
  }
  byId('currentMonth').onclick = () => {
    const now = new Date()
    pick({ year: now.getFullYear(), month: now.getMonth() + 1 })
  }
  paint()
  months[selected.month - 1].autofocus = true
  dialog.showModal()
}

const key = 'widget.appearance.v1'
const defaults = { transparency: 30, theme: 'auto' }
function readAppearance() {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? 'null')
    if (
      Number.isInteger(saved?.transparency) &&
      saved.transparency >= 0 &&
      saved.transparency <= 100 &&
      ['auto', 'light', 'dark'].includes(saved.theme)
    )
      return {
        transparency: Number(saved.transparency),
        theme: String(saved.theme),
      }
  } catch {
    /* WebView storage may be unavailable. */
  }
  return { ...defaults }
}
export function initializeAppearance() {
  const prefs = readAppearance()
  const dark = window.matchMedia?.('(prefers-color-scheme: dark)')
  const apply = () => {
    const app = byId('app')
    app.style.setProperty(
      '--panel-alpha',
      String((100 - prefs.transparency) / 100),
    )
    app.classList.toggle('clear', prefs.transparency === 100)
    app.classList.toggle('contrast', prefs.transparency >= 55)
    document.documentElement.classList.toggle(
      'dark',
      prefs.theme === 'dark' || (prefs.theme === 'auto' && !!dark?.matches),
    )
  }
  dark?.addEventListener('change', apply)
  apply()
  byId('appearance').onclick = () => {
    template('appearance-settings')
    const slider = dialog.querySelector<HTMLInputElement>('#transparency')!
    const presets = dialog.querySelectorAll<HTMLButtonElement>('[data-level]')
    const themes = dialog.querySelectorAll<HTMLButtonElement>('[data-theme]')
    const paint = () => {
      slider.value = String(prefs.transparency)
      byId('percentage').textContent = slider.value + '%'
      presets.forEach((b) =>
        b.setAttribute(
          'aria-pressed',
          String(b.dataset.level === slider.value),
        ),
      )
      themes.forEach((b) =>
        b.setAttribute('aria-pressed', String(b.dataset.theme === prefs.theme)),
      )
    }
    const save = () => {
      apply()
      paint()
      try {
        localStorage.setItem(key, JSON.stringify(prefs))
      } catch {
        byId('percentage').textContent += ' · 이번 실행에만 적용'
      }
    }
    slider.oninput = () => {
      prefs.transparency = slider.valueAsNumber
      save()
    }
    presets.forEach(
      (b) =>
        (b.onclick = () => {
          prefs.transparency = Number(b.dataset.level)
          save()
        }),
    )
    themes.forEach(
      (b) =>
        (b.onclick = () => {
          prefs.theme = b.dataset.theme!
          save()
        }),
    )
    byId('resetStyle').onclick = () => {
      Object.assign(prefs, defaults)
      save()
    }
    paint()
    dialog.showModal()
  }
}
