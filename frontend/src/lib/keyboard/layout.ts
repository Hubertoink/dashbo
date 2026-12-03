import type { KeyboardPreferences } from './preferences';

function icon(paths:string) {
  return `<svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths}</svg>`;
}
const actions: Record<string, string> = {
  '{shift}': icon('<path d="M12 4 4 12h4.5v7h7v-7H20Z"/><path class="caps-line" d="M8.5 22h7"/>'),
  '{erase}': icon('<path d="M21 5H9l-6 7 6 7h12V5Z"/><path d="m17 9-5 6m0-6 5 6"/>'),
  '{symbols}': '123', '{symbols2}': '#+=', '{letters}': 'ABC',
  '{gap}': '&nbsp;', '{advance}': 'Weiter', '{return}': icon('<path d="M20 5v6a4 4 0 0 1-4 4H5m4-4-4 4 4 4"/>'),
  '{dismiss}': icon('<path d="m6 9 6 6 6-6"/>'),
  '{media}': icon('<circle cx="12" cy="12" r="9"/><path d="M8.5 14.5q3.5 4 7 0M9 9.5h.01M15 9.5h.01"/>'), '{acceptTime}': 'OK', '{colon}': ':'
};

const labels: Record<string, string> = {
  '{shift}': 'Umschalten', '{erase}': 'Rücktaste', '{symbols}': 'Ziffern und Zeichen', '{symbols2}': 'Weitere Zeichen',
  '{letters}': 'Buchstaben', '{gap}': 'Leertaste', '{advance}': 'Nächstes Feld',
  '{return}': 'Eingabe', '{dismiss}': 'Tastatur schließen', '{media}': 'Emojis und GIFs',
  '{acceptTime}': 'Uhrzeit übernehmen', '{colon}': 'Zu Minuten wechseln'
};

// Only opaque action names go through simple-keyboard. The focused DOM field owns all input.
export function makeLayout(language: KeyboardPreferences['language']) {
  const values = new Map<string, string>();
  const display = { ...actions };
  const buttonAttributes = Object.entries(labels).map(([buttons, value]) => ({ buttons, attribute: 'aria-label', value }));
  function row(chars: string) {
    return Array.from(chars, char => {
      const key = '{char' + char.codePointAt(0) + '}';
      values.set(key, char);
      display[key] = ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' } as Record<string, string>)[char] || char;
      return key;
    }).join(' ');
  }
  const lines = language === 'de' ? ['qwertzuiopü', 'asdfghjklöä', 'yxcvbnmß'] : ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'];
  const bottom = (mode:string) => mode+' {media} '+row(',')+' {gap} '+row('.')+' {advance} {return} {dismiss}';
  function letters(shift: boolean) {
    const rows = lines.map(line => row(shift ? line.toUpperCase().replace('SS', 'ẞ') : line));
    return [rows[0], rows[1], '{shift} ' + rows[2] + ' {erase}', bottom('{symbols}')];
  }
  return {
    layout: {
      default: letters(false), shift: letters(true),
      symbols: [row('1234567890'), row('@#€%&*-+/='), '{symbols2} '+row('!?()"\':;_')+' {erase}', bottom('{letters}')],
      symbols2: [row('[]{}<>^~|\\'), row('$£¥°§•…«»'), '{symbols} '+row('´`¿¡¨¬')+' {erase}', bottom('{letters}')],
      time: [row('123') + ' {erase}', row('456') + ' {advance}', row('789') + ' {dismiss}', '{colon} ' + row('0') + ' {acceptTime}']
    },
    values, display, buttonAttributes
  };
}
