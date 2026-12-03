type Field = HTMLInputElement | HTMLTextAreaElement;
type Context = 'event' | 'task' | 'place' | 'note' | 'search';
type Language = 'de' | 'en';

const words = {
  de: {
    event: 'Geburtstag Familienessen Arzttermin Fußballtraining Elternabend Zahnarzt Mittagessen Abendessen Besprechung Ferien Schulbeginn Training Ausflug Urlaub Treffen Abholung',
    task: 'Einkaufen Aufräumen Anrufen Abholen Überweisen Vorbereiten Mitbringen Sortieren Bestellen Buchen Wäsche Spülmaschine Hausaufgaben Milch Brot Brötchen Obst Gemüse',
    place: 'Zuhause Schule Kindergarten Büro Sporthalle Turnhalle Sportplatz Bahnhof Flughafen Arztpraxis Schwimmbad Bibliothek Rathaus Spielplatz Restaurant Park',
    note: 'Bitte Treffpunkt Mitbringen gemeinsam morgen heute später abholen einpacken vorbereiten anrufen daran denken Unterlagen Trinkflasche Sportsachen',
    search: 'Geburtstag Arzttermin Einkauf Training Schule Urlaub Treffen Elternabend Zahnarzt Hausaufgaben'
  },
  en: {
    event: 'Birthday Dinner Appointment Training Meeting Lunch Breakfast Practice Holiday Trip School Pickup Celebration Wedding',
    task: 'Buy Collect Call Book Prepare Bring Pay Clean Return Order Groceries Laundry Homework Milk Bread Fruit Vegetables',
    place: 'Home School Office Station Airport Playground Gym Library Restaurant Hospital Park Pool Kindergarten',
    note: 'Please Remember Bring Meet tomorrow today later together collect prepare call documents bottle equipment',
    search: 'Birthday Appointment Groceries Training School Holiday Meeting Homework'
  }
};

const following: Record<Language, Record<string, string>> = {
  de: { bitte: 'mitbringen abholen anrufen', mit: 'der dem Freunden', zum: 'Training Arzt Bahnhof', zur: 'Schule Arbeit Feier', im: 'Büro Park Garten', beim: 'Arzt Training Zahnarzt', für: 'morgen heute später', nicht: 'vergessen mitbringen', morgen: 'früh Mittag Abend', am: 'Montag Dienstag Wochenende' },
  en: { please: 'bring collect call', at: 'home school work', after: 'school lunch work', to: 'school work practice', for: 'tomorrow today later', tomorrow: 'morning afternoon evening', pick: 'up', remember: 'to the' }
};

function fieldLabel(field: Field) {
  return [field.name, field.id, field.placeholder, field.getAttribute('aria-label'), field.labels?.[0]?.textContent?.trim().slice(0, 120)].join(' ');
}

export function acceptsMedia(field: Field) {
  if (field.hasAttribute('data-no-media') || !normalText(field)) return false;
  return !privateField(field);
}

function normalText(field: Field) {
  return field instanceof HTMLTextAreaElement || field.type === 'text' || field.type === 'search';
}

function privateField(field: Field) {
  const hint = field.autocomplete.toLowerCase();
  if ((hint && hint !== 'on') || field.hasAttribute('data-private')) return true;
  if (field.form?.querySelector('input[type="password"]')) return true;
  return /passw|kennwort|secret|token|api.?key|client.?id|pin\b|schlüssel|mail|benutzername|username|anmeld|telefon|adresse|address|straße|strasse|postleitzahl|zugang|bestätigungscode|one.?time|otp\b|iban|kreditkarte|credit.?card|\burl\b|https?:|vorname|nachname|\bname\b/i.test(fieldLabel(field));
}

export function predictionContext(field: Field): Context | null {
  if (!normalText(field) || privateField(field) || field.matches('[data-no-media],[data-no-suggestions]') || field.spellcheck === false) return null;
  const context = field.dataset.kbContext;
  if (context === 'event' || context === 'task' || context === 'place' || context === 'note' || context === 'search') return context;
  const label = fieldLabel(field);
  if (field.type === 'search') return 'search';
  const formId = field.form?.id || '';
  if (!/event|task/.test(formId)) return null;
  if (/\bort\b|location/i.test(label)) return 'place';
  if (/aufgab|todo|erledig/i.test(label)) return 'task';
  if (field instanceof HTMLTextAreaElement) return 'note';
  if (/titel|geplant|title/i.test(label)) return formId.includes('task') ? 'task' : 'event';
  return null;
}

export type Prediction = { word: string; start: number; end: number };

export function predict(field: Field, language: Language): Prediction[] {
  const context = predictionContext(field);
  const start = field.selectionStart;
  const end = field.selectionEnd;
  if (!context || start === null || start !== end) return [];
  const text = field.value;
  const before = text.slice(0, start);
  const left = before.match(/[\p{L}\p{M}]+$/u)?.[0] || '';
  const right = text.slice(end).match(/^[\p{L}\p{M}]+/u)?.[0] || '';
  const previous = before.slice(0, start - left.length).trimEnd().match(/[\p{L}\p{M}]+$/u)?.[0]?.toLocaleLowerCase(language);
  const phrase = (previous && following[language][previous]) || '';
  const pool = [phrase, words[language][context], ...Object.values(words[language])].join(' ').split(/\s+/).filter(Boolean);
  const fold = (s: string) => s.toLocaleLowerCase(language).normalize('NFD').replace(/\p{M}/gu, '').replace(/ß/g, 'ss');
  const prefix = fold(left);
  const seen = new Set<string>();
  const result: Prediction[] = [];
  for (const word of pool) {
    const normalized = fold(word);
    if (seen.has(normalized) || !normalized.startsWith(prefix) || normalized === fold(left + right)) continue;
    seen.add(normalized);
    result.push({word, start: start - left.length, end: end + right.length});
    if (result.length === 3) break;
  }
  return result;
}
