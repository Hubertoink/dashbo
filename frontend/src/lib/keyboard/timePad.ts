export function createTimePad() {
  const panel = document.createElement('div');
  panel.className = 'dashbo-time-display';
  const label = document.createElement('span');
  const output = document.createElement('output');
  const message = document.createElement('span');
  message.className = 'dashbo-time-hint';
  panel.append(label, output, message);
  let input: HTMLInputElement | null = null;
  let digits: string | null = null;
  let initial = '';

  function write(value: string) {
    if (!input || input.value === value) return;
    input.value = value;
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.dispatchEvent(new Event('change', { bubbles: true }));
  }

  function render(error = '') {
    if (!input) return;
    const value = digits ?? input.value.replace(':', '').slice(0, 4);
    const padded = value.padEnd(4, '–');
    output.value = padded.slice(0, 2) + ':' + padded.slice(2);
    message.textContent = error || '24 h';
  }

  function finish() {
    if (digits === null) return;
    if (!digits) write('');
    else write(digits.slice(0, 2).padStart(2, '0') + ':' + digits.slice(2).padEnd(2, '0'));
    digits = null;
  }

  return {
    panel,
    open(target: HTMLInputElement) {
      input = target;
      initial = target.value;
      digits = null;
      label.textContent = target.getAttribute('aria-label') || target.labels?.[0]?.textContent?.trim() || 'Uhrzeit';
      output.setAttribute('aria-label', 'Zeiteingabe');
      render();
    },
    close(cancel = false) {
      if (cancel && digits !== null) write(initial);
      else finish();
      digits = null;
      input = null;
    },
    press(key: string, value?: string) {
      if (!input) return false;
      if (key === '{erase}') {
        digits = (digits ?? input.value.replace(':', '').slice(0, 4)).slice(0, -1);
      } else if (key === '{colon}') {
        if (digits?.length === 1) digits = digits.padStart(2, '0');
      } else if (value && /^\d$/.test(value)) {
        let next = (digits === null || digits.length === 4 ? '' : digits) + value;
        if (next.length === 1 && Number(next) > 2) next = '0' + next;
        if (Number(next.slice(0, 2)) > 23) { render('Stunde 00–23'); return true; }
        if (next.length === 3 && Number(next[2]) > 5) { render('Minuten 00–59'); return true; }
        digits = next;
        if (digits.length === 4) write(digits.slice(0, 2) + ':' + digits.slice(2));
      } else return false;
      render();
      return true;
    }
  };
}
