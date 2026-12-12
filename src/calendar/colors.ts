// Google Calendar event color IDs. An empty selection inherits the calendar color.
export const eventColors = [
  { id: '', name: '캘린더 기본색', hex: '#4285f4' },
  { id: '1', name: '라벤더', hex: '#7986cb' },
  { id: '2', name: '세이지', hex: '#33b679' },
  { id: '3', name: '포도', hex: '#8e24aa' },
  { id: '4', name: '플라밍고', hex: '#e67c73' },
  { id: '5', name: '바나나', hex: '#f6bf26' },
  { id: '6', name: '귤', hex: '#f4511e' },
  { id: '7', name: '공작', hex: '#039be5' },
  { id: '8', name: '그래파이트', hex: '#616161' },
  { id: '9', name: '블루베리', hex: '#3f51b5' },
  { id: '10', name: '바질', hex: '#0b8043' },
  { id: '11', name: '토마토', hex: '#d50000' },
]
export function eventColor(id?: string) {
  return (eventColors.find((c) => c.id === id) ?? eventColors[0]).hex
}
