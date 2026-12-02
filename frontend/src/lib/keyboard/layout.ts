import type { KeyboardPreferences } from './preferences';

const actions: Record<string, string> = {
  '{shift}': '⇧', '{erase}': '\uf12f', '{symbols}': '123', '{letters}': 'ABC',
  '{gap}': '␣', '{advance}': 'Weiter', '{return}': '↵', '{dismiss}': '⌄',
  '{media}': '☺', '{acceptTime}': 'OK', '{colon}': ':'
};

const labels: Record<string, string> = {
  '{shift}': 'Umschalten', '{erase}': 'Rücktaste', '{symbols}': 'Ziffern und Zeichen',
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
  function letters(shift: boolean) {
    const rows = lines.map(line => row(shift ? line.toUpperCase().replace('SS', 'ẞ') : line));
    return [rows[0] + ' {erase}', rows[1], '{shift} ' + rows[2], '{symbols} {media} ' + row(',.') + ' {gap} {advance} {return} {dismiss}'];
  }
  return {
    layout: {
      default: letters(false), shift: letters(true),
      symbols: [row('1234567890') + ' {erase}', row('@#€$%&*-+/='), row('!?()[]{}<>'),
        row('\'":;_\\|~^'), '{letters} {media} ' + row(',.') + ' {gap} {advance} {return} {dismiss}'],
      time: [row('123') + ' {erase}', row('456') + ' {advance}', row('789') + ' {dismiss}', '{colon} ' + row('0') + ' {acceptTime}']
    },
    values, display, buttonAttributes
  };
}
