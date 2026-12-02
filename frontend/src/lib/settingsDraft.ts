import { getContext, setContext } from 'svelte';
import { writable } from 'svelte/store';

type Entry = {
  label: string;
  saved: unknown;
  value: unknown;
  commit: (value: unknown) => Promise<unknown>;
  error: string | null;
};
type DraftState = {
  count: number;
  saving: boolean;
  errors: string[];
  confirmLeave: boolean;
};
const context = Symbol('settings draft');
const equal = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

export function createSettingsDraft() {
  const entries = new Map<string, Entry>();
  const state = writable<DraftState>({ count: 0, saving: false, errors: [], confirmLeave: false });
  let saving = false;
  let approvedUntil = 0;
  let leaveRequest: Promise<boolean> | null = null;
  let answerLeave: ((value: boolean) => void) | null = null;
  const dirty = () => [...entries.values()].filter(e => !equal(e.saved, e.value));

  function publish() {
    const changed = dirty();
    state.set({count: changed.length, saving, errors: changed.flatMap(e => e.error ? [e.label + ' – ' + e.error] : []), confirmLeave: !!leaveRequest});
  }

  function track<T>(key: string, label: string, initialValue: T, value: T, persist: (value: T) => unknown | Promise<unknown>) {
    const entry = entries.get(key);
    const commit = async (v: unknown) => persist(v as T);
    if (!entry) {
      entries.set(key, {label, saved: structuredClone(initialValue), value: structuredClone(value), commit, error: null});
      if (!equal(value, initialValue)) publish();
      return;
    }
    entry.commit = commit;
    if (equal(entry.value, value)) return;
    entry.value = structuredClone(value);
    entry.error = null;
    approvedUntil = 0;
    publish();
  }

  function field<T>(key: string, label: string, value: T, persist: (value: T) => unknown | Promise<unknown>) {
    track(key, label, value, value, persist);
  }

  // Refreshes from direct actions, such as a background upload, keep unrelated edits intact.
  function hydrate<T>(key: string, remote: T): T {
    const entry = entries.get(key);
    if (!entry) return remote;
    if (!equal(entry.value, entry.saved)) return structuredClone(entry.value) as T;
    entry.saved = structuredClone(remote);
    entry.value = structuredClone(remote);
    return remote;
  }

  function forget(key: string) {
    if (entries.delete(key)) publish();
  }

  async function save(): Promise<boolean> {
    if (saving) return false;
    const batch = dirty().map(entry => ({ entry, commit: entry.commit, value: structuredClone(entry.value) }));
    if (!batch.length) return true;
    saving = true;
    publish();
    try {
      for (const {entry, value, commit} of batch) {
        try {
          await commit(value);
          entry.saved = value;
          entry.error = null;
        } catch (e) {
          entry.error = e instanceof Error ? e.message : String(e || 'Speichern fehlgeschlagen.');
        }
      }
    } finally {
      saving = false;
      publish();
    }
    return dirty().length === 0;
  }

  function needsGuard() {
    return saving || (dirty().length > 0 && Date.now() >= approvedUntil);
  }
  function guardNavigation() {
    if (!saving && approvedUntil > Date.now()) {
      approvedUntil = 0;
      return false;
    }
    return needsGuard();
  }
  function allowLeave(): Promise<boolean> {
    if (saving) return Promise.resolve(false);
    if (!needsGuard()) return Promise.resolve(true);
    if (!leaveRequest) {
      leaveRequest = new Promise(resolve => { answerLeave = resolve; });
      publish();
    }
    return leaveRequest;
  }
  function resolveLeave(leave: boolean) {
    if (leave) approvedUntil = Date.now() + 10_000;
    answerLeave?.(leave);
    answerLeave = null;
    leaveRequest = null;
    publish();
  }
  return {state, track, field, hydrate, forget, save, needsGuard, guardNavigation, allowLeave, resolveLeave};
}

export function provideSettingsDraft() {
  return setContext(context, createSettingsDraft());
}
export function settingsDraft(): ReturnType<typeof createSettingsDraft> {
  return getContext(context);
}
