type CalendarQuestion = {kind: 'confirm'} | {kind: 'choose'; choices: {id: string; label: string}[]};

function normalized(text: string) {
  return text.toLocaleLowerCase('de').normalize('NFKC').replace(/[^\p{L}\p{N}:]+/gu, ' ').trim();
}

export function matchSpokenCalendarAnswer(answer: string, prompt: CalendarQuestion): string | null {
  const phrase = normalized(answer);
  if (/^(?:nein(?: danke)?|abbrechen|abbruch|lieber nicht|doch nicht|stopp)$/.test(phrase)) return 'no';
  if (prompt.kind === 'confirm') {
    return /^(?:ja(?: bitte| genau| mach das)?|bestätigen|ich bestätige|genau|mach das)$/.test(phrase) ? 'yes' : null;
  }
  const labels = prompt.choices.filter(item => normalized(item.label) === phrase);
  if (labels.length === 1) return labels[0].id;
  if (prompt.choices.some(item => item.id === 'series') && /^(?:(?:die )?(?:ganze|gesamte|komplette) serie|alle(?: termine| vorkommen)?)(?: bitte)?$/.test(phrase)) return 'series';
  if (prompt.choices.some(item => item.id === 'occurrence') && /^(?:nur (?:den einen|diesen|diesmal|dieses vorkommen)|einzeltermin)(?: bitte)?$/.test(phrase)) return 'occurrence';
  const position = phrase.match(/^(?:(?:der|die|das|den|nummer|option|termin) )?(\d+|erst(?:e|en)|zweit(?:e|en)|dritt(?:e|en)|viert(?:e|en)|fünft(?:e|en)|letzt(?:e|en))(?: termin| option)?(?: bitte)?$/)?.[1];
  if (!position) return null;
  const ordinals = ['erst', 'zweit', 'dritt', 'viert', 'fünft'];
  const index = /^\d+$/.test(position) ? Number(position) - 1 : position.startsWith('letzt')
    ? prompt.choices.length - 1 : ordinals.findIndex(word => position.startsWith(word));
  return prompt.choices[index]?.id ?? null;
}

export function isBinaryClarification(question: string) {
  // Only offer yes/no when the wording presents a single closed question.
  return /^(?:meinst|möchtest|willst|kannst|hast|soll|sollen|ist|sind|stimmt|passt)\b/i.test(question.trim())
    && !/\boder\b/i.test(question) && question.trim().endsWith('?');
}
