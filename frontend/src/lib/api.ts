import { isDesktop, desktopRequest, uploadDesktopBackground } from './desktop';
import type { BackgroundMotif } from './animatedBackgrounds';
import type { FieldAppearance } from './livingField/appearance';
import type { ClockStyle } from './clockStyle';
import { edgeFetchJson, getEdgeBaseUrlFromStorage, getEdgeTokenFromStorage } from './edge';

export type EventDto = {
  id: number;
  occurrenceId: string;
  source?: 'dashbo' | 'web' | 'outlook';
  webCalendarId?: number;
  externalId?: string | null;
  title: string;
  description: string | null;
  location: string | null;
  startAt: string;
  endAt: string | null;
  seriesStartAt?: string;
  seriesEndAt?: string | null;
  allDay: boolean;
  tag: TagDto | null;
  person: PersonDto | null;
  persons?: PersonDto[];
  recurrence: { freq: 'weekly' | 'monthly'; interval: number; until: string | null; timeZone?: string | null } | null;
  createdAt: string;
  updatedAt: string;
};

export function eventColor(event: EventDto) {
  return event.tag?.color ?? event.persons?.[0]?.color ?? event.person?.color;
}

export type OutlookStatusDto = {
  connected: boolean;
  expiresAt: string | null;
  scope: string | null;
};

export type OutlookConnectionDto = {
  id: number;
  email: string | null;
  displayName: string | null;
  color: TagColorKey;
  expiresAt: string | null;
  scope: string | null;
};

export type HueStatusDto = {
  configured: boolean;
  available: boolean;
  bridgeUrl: string | null;
  lightsCount?: number;
  error?: string | null;
};

export type HueLightDto = {
  id: string;
  name: string;
  on: boolean;
  brightness: number | null;
  colorHex: string | null;
};

export type HueRoomDto = {
  id: string;
  name: string;
  groupedLightId: string | null;
  on: boolean;
  brightness: number | null;
  lightCount: number;
};

export type TodoItemDto = {
  connectionId: number;
  connectionLabel: string;
  color: TagColorKey;
  listId: string;
  taskId: string;
  title: string;
  status: string;
  completed: boolean;
  startAt?: string | null;
  dueAt: string | null;
  bodyPreview: string | null;
  updatedAt: string | null;
  completedAt: string | null;
};

export type TodosResponseDto = {
  listName: string;
  listNames?: string[];
  items: TodoItemDto[];
};

export type NewsFeedId = 'zeit' | 'guardian' | 'newyorker' | 'sz';
export type NewsLinkTarget = 'same' | 'external';

export type NewsItemDto = {
  source?: NewsFeedId;
  title: string;
  url: string;
  publishedAt: string | null;
  teaser?: string | null;
  imageUrl?: string | null;
};

export type NewsResponseDto = {
  stale?: boolean;
  fetchedAt?: string | null;
  enabled: boolean;
  source: 'zeit' | 'guardian' | 'newyorker' | 'sz' | 'mixed';
  items: NewsItemDto[];
  error?: string;
};

export type SpotifyNowPlayingDto = {
  enabled: boolean;
  active: boolean;
  isPlaying?: boolean;
  title?: string | null;
  artist?: string | null;
  album?: string | null;
  imageUrl?: string | null;
  source?: string | null;
  deviceName?: string | null;
  deviceType?: string | null;
  progressMs?: number | null;
  error?: string;
};

export type TagColorKey = 'fuchsia' | 'cyan' | 'emerald' | 'amber' | 'rose' | 'violet' | 'sky' | 'lime';

// Either one of the predefined palette keys or a custom hex color (#RRGGBB)
export type PersonColorKey = TagColorKey | string;

export type TagDto = {
  id: number;
  name: string;
  // Either one of the predefined palette keys or a custom hex color (#RRGGBB)
  color: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
};

export type PersonDto = {
  id: number;
  name: string;
  // Either one of the predefined palette keys or a custom hex color (#RRGGBB)
  color: string;
  sortOrder: number;
  createdAt: string;
  updatedAt: string;
};

const API_BASE = '/api';

function getToken(): string | null {
  if (typeof localStorage === 'undefined') return null;
  return localStorage.getItem('dashbo_token');
}

export function getStoredToken(): string | null {
  return getToken();
}

export function setToken(token: string | null) {
  if (typeof localStorage === 'undefined') return;
  const previous = getToken();
  if (!token) localStorage.removeItem('dashbo_token');
  else localStorage.setItem('dashbo_token', token);
  if (previous !== token && typeof window !== 'undefined') window.dispatchEvent(new Event('dashbo:session-changed'));
}

export function decodeJwtPayload<T = any>(token: string): T | null {
  try {
    const parts = String(token).split('.');
    if (parts.length < 2) return null;
    const base64 = parts[1].replace(/-/g, '+').replace(/_/g, '/');
    const padded = base64.padEnd(Math.ceil(base64.length / 4) * 4, '=');
    const json = atob(padded);
    return JSON.parse(json) as T;
  } catch {
    return null;
  }
}

async function api<T>(path: string, init?: RequestInit): Promise<T> {
  if (isDesktop()) return desktopRequest<T>(path, init);
  const token = getToken();
  const resp = await fetch(`${API_BASE}${path}`, {
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...(init?.headers || {})
    },
    ...init
  });

  if (!resp.ok) {
    const contentType = resp.headers.get('content-type') || '';
    if (contentType.includes('application/json')) {
      const data = (await resp.json().catch(() => null)) as any;
      const msg = typeof data?.message === 'string' ? data.message : JSON.stringify(data);
      throw new Error(`API ${resp.status}: ${msg}`);
    }
    const text = await resp.text();
    throw new Error(`API ${resp.status}: ${text}`);
  }

  if (resp.status === 204) return undefined as T;
  return (await resp.json()) as T;
}

async function apiForm<T>(path: string, form: FormData, init?: RequestInit): Promise<T> {
  const token = getToken();
  const resp = await fetch(`${API_BASE}${path}`, {
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
      ...(init?.headers || {})
    },
    method: 'POST',
    body: form,
    ...init
  });

  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(`API ${resp.status}: ${text}`);
  }

  return (await resp.json()) as T;
}

async function edgeApi<T>(path: string, init?: RequestInit): Promise<T> {
  const edgeBaseUrl = getEdgeBaseUrlFromStorage();
  if (!edgeBaseUrl) throw new Error('edge_not_configured');
  const edgeToken = getEdgeTokenFromStorage();
  return edgeFetchJson<T>(edgeBaseUrl, path, edgeToken || undefined, init);
}

function shouldUseEdgeForHue(): boolean {
  return !isDesktop() && Boolean(getEdgeBaseUrlFromStorage());
}

export async function fetchEvents(from: Date, to: Date, options?: {fresh?: boolean}): Promise<EventDto[]> {
  const qs = new URLSearchParams({ from: from.toISOString(), to: to.toISOString() });
  if (options?.fresh) qs.set('fresh','1');
  return api<EventDto[]>(`/events?${qs.toString()}`);
}

export type CalendarSyncFeedDto = {
  enabled: boolean;
  url: string | null;
  webcalUrl: string | null;
  createdAt: string | null;
  updatedAt: string | null;
  disabledAt: string | null;
};

export async function fetchCalendarSyncFeed(): Promise<CalendarSyncFeedDto> {
  return api<CalendarSyncFeedDto>('/calendar-sync/feed');
}

export async function enableCalendarSyncFeed(): Promise<CalendarSyncFeedDto> {
  return api<CalendarSyncFeedDto>('/calendar-sync/feed', { method: 'POST' });
}

export async function regenerateCalendarSyncFeed(): Promise<CalendarSyncFeedDto> {
  return api<CalendarSyncFeedDto>('/calendar-sync/feed/regenerate', { method: 'POST' });
}

export async function disableCalendarSyncFeed(): Promise<CalendarSyncFeedDto> {
  return api<CalendarSyncFeedDto>('/calendar-sync/feed', { method: 'DELETE' });
}

export type CalendarSyncProvider = 'outlook' | 'google';

export type CalendarProviderSyncTargetDto = {
  id: number;
  provider: CalendarSyncProvider;
  providerConnectionId: number;
  providerUserId: number;
  connectionLabel: string;
  connectionEmail: string | null;
  externalCalendarId: string | null;
  externalCalendarName: string;
  enabled: boolean;
  lastSyncedAt: string | null;
  lastError: string | null;
  createdAt: string | null;
  updatedAt: string | null;
};

export async function fetchCalendarProviderSyncTargets(): Promise<CalendarProviderSyncTargetDto[]> {
  return api<CalendarProviderSyncTargetDto[]>('/calendar-sync/targets');
}

export async function enableCalendarProviderSyncTarget(input: {
  provider: CalendarSyncProvider;
  connectionId: number;
}): Promise<CalendarProviderSyncTargetDto[]> {
  return api<CalendarProviderSyncTargetDto[]>('/calendar-sync/targets', { method: 'POST', body: JSON.stringify(input) });
}

export async function syncCalendarProviderSyncTarget(id: number): Promise<{ ok: true; result: unknown; targets: CalendarProviderSyncTargetDto[] }> {
  return api<{ ok: true; result: unknown; targets: CalendarProviderSyncTargetDto[] }>(`/calendar-sync/targets/${id}/sync`, { method: 'POST' });
}

export async function deleteCalendarProviderSyncTarget(id: number): Promise<{ ok: true; targets: CalendarProviderSyncTargetDto[] }> {
  return api<{ ok: true; targets: CalendarProviderSyncTargetDto[] }>(`/calendar-sync/targets/${id}`, { method: 'DELETE' });
}

export async function fetchOutlookStatus(): Promise<OutlookStatusDto> {
  return api<OutlookStatusDto>('/outlook/status');
}

export async function getOutlookAuthUrl(): Promise<{ url: string }> {
  return api<{ url: string }>('/outlook/auth-url', { method: 'POST' });
}

export async function disconnectOutlook(): Promise<{ ok: true }> {
  return api<{ ok: true }>('/outlook/disconnect', { method: 'POST' });
}

export async function listOutlookConnections(): Promise<OutlookConnectionDto[]> {
  return api<OutlookConnectionDto[]>('/outlook/connections');
}

export async function setOutlookConnectionColor(id: number, color: TagColorKey): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/outlook/connections/${id}/color`, { method: 'POST', body: JSON.stringify({ color }) });
}

export async function disconnectOutlookConnection(id: number): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/outlook/connections/${id}/disconnect`, { method: 'POST' });
}

export type GoogleStatusDto = {
  connected: boolean;
  expiresAt: string | null;
  scope: string | null;
};

export type GoogleConnectionDto = {
  id: number;
  email: string | null;
  displayName: string | null;
  expiresAt: string | null;
  scope: string | null;
};

export async function fetchGoogleStatus(): Promise<GoogleStatusDto> {
  return api<GoogleStatusDto>('/google/status');
}

export async function getGoogleAuthUrl(): Promise<{ url: string }> {
  return api<{ url: string }>('/google/auth-url', { method: 'POST' });
}

export async function listGoogleConnections(): Promise<GoogleConnectionDto[]> {
  return api<GoogleConnectionDto[]>('/google/connections');
}

export async function disconnectGoogleConnection(id: number): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/google/connections/${id}/disconnect`, { method: 'POST' });
}

export async function fetchHueStatus(): Promise<HueStatusDto> {
  if (shouldUseEdgeForHue()) return edgeApi<HueStatusDto>('/api/hue/status');
  return api<HueStatusDto>('/hue/status');
}

export async function fetchHueLights(): Promise<{ lights: HueLightDto[] }> {
  if (shouldUseEdgeForHue()) return edgeApi<{ lights: HueLightDto[] }>('/api/hue/lights');
  return api<{ lights: HueLightDto[] }>('/hue/lights');
}

export async function setHueLightState(
  id: string,
  input: { on?: boolean; brightness?: number; hexColor?: string }
): Promise<{ ok: true }> {
  if (shouldUseEdgeForHue()) {
    return edgeApi<{ ok: true }>(`/api/hue/lights/${encodeURIComponent(id)}/state`, {
      method: 'POST',
      body: JSON.stringify(input),
      headers: { 'Content-Type': 'application/json' }
    });
  }
  return api<{ ok: true }>(`/hue/lights/${encodeURIComponent(id)}/state`, {
    method: 'POST',
    body: JSON.stringify(input)
  });
}

export async function pairHueBridge(input?: { bridgeUrl?: string }): Promise<{ ok: true; bridgeUrl: string; status: HueStatusDto }> {
  if (shouldUseEdgeForHue()) {
    return edgeApi<{ ok: true; bridgeUrl: string; status: HueStatusDto }>('/api/hue/pair', {
      method: 'POST',
      body: JSON.stringify(input ?? {}),
      headers: { 'Content-Type': 'application/json' }
    });
  }
  return api<{ ok: true; bridgeUrl: string; status: HueStatusDto }>('/hue/pair', {
    method: 'POST',
    body: JSON.stringify(input ?? {})
  });
}

export async function fetchHueRooms(): Promise<{ rooms: HueRoomDto[] }> {
  if (shouldUseEdgeForHue()) return edgeApi<{ rooms: HueRoomDto[] }>('/api/hue/rooms');
  return api<{ rooms: HueRoomDto[] }>('/hue/rooms');
}

export async function setHueRoomState(
  groupedLightId: string,
  input: { on?: boolean; brightness?: number }
): Promise<{ ok: true }> {
  if (shouldUseEdgeForHue()) {
    return edgeApi<{ ok: true }>(`/api/hue/rooms/${encodeURIComponent(groupedLightId)}/state`, {
      method: 'POST',
      body: JSON.stringify(input),
      headers: { 'Content-Type': 'application/json' }
    });
  }
  return api<{ ok: true }>(`/hue/rooms/${encodeURIComponent(groupedLightId)}/state`, {
    method: 'POST',
    body: JSON.stringify(input)
  });
}

export async function fetchTodos(): Promise<TodosResponseDto> {
  return api<TodosResponseDto>('/todos');
}

export async function fetchSpotifyNowPlaying(): Promise<SpotifyNowPlayingDto> {
  return api<SpotifyNowPlayingDto>('/spotify/now-playing');
}

export async function updateTodo(input: {
  connectionId: number;
  listId: string;
  taskId: string;
  title?: string;
  completed?: boolean;
  description?: string | null;
  startAt?: string | null;
  dueAt?: string | null;
}): Promise<{ ok: true }> {
  return api<{ ok: true }>('/todos/update', { method: 'POST', body: JSON.stringify(input) });
}

export async function createTodo(input: {
  connectionId?: number;
  listName?: string;
  title: string;
  description?: string | null;
  startAt?: string | null;
  dueAt?: string | null;
}): Promise<{ ok: true; notice?: string }> {
  return api<{ ok: true; notice?: string }>('/todos/create', { method: 'POST', body: JSON.stringify(input) });
}

// A numeric event ID is only unique within its source calendar.
export function calendarPath(path: string, webCalendarId: number | null, query = new URLSearchParams()) {
  if (webCalendarId !== null) {
    if (!isDesktop() || !Number.isSafeInteger(webCalendarId) || webCalendarId <= 0) throw new Error('Ungültiger Familien-Webkalender.');
    query.set('calendarId', String(webCalendarId));
    path = '/outlook/dashbohub' + path;
  }
  return path + (query.size ? '?' + query.toString() : '');
}

function eventCalendar(event: EventDto) {
  if (event.source === 'outlook') throw new Error('Dieser Outlook-Termin ist schreibgeschützt.');
  if (event.source === 'web' && !event.webCalendarId) throw new Error('Der Webkalender dieses Termins ist unbekannt.');
  return event.source === 'web' ? event.webCalendarId! : null;
}

export async function createEvent(input: {
  title: string;
  description?: string | null;
  location?: string | null;
  startAt: string;
  endAt?: string | null;
  allDay?: boolean;
  tagId?: number | null;
  personId?: number | null;
  personIds?: number[] | null;
  recurrence?: 'weekly' | 'monthly' | null;
  recurrenceInterval?: number;
  recurrenceUntil?: string | null;
  recurrenceTimeZone?: string | null;
}, webCalendarId: number | null): Promise<EventDto> {
  return api<EventDto>(calendarPath('/events', webCalendarId), { method: 'POST', body: JSON.stringify(input) });
}

export async function updateEvent(
  event: EventDto,
  patch: {
    title?: string;
    description?: string | null;
    location?: string | null;
    startAt?: string;
    endAt?: string | null;
    allDay?: boolean;
    tagId?: number | null;
    personId?: number | null;
    personIds?: number[] | null;
    recurrence?: 'weekly' | 'monthly' | null;
    recurrenceInterval?: number;
    recurrenceUntil?: string | null;
    recurrenceTimeZone?: string | null;
    scope?: 'series' | 'occurrence';
    occurrenceStartAt?: string;
    expectedUpdatedAt?: string;
  }
): Promise<EventDto> {
  const path = patch.expectedUpdatedAt && !isDesktop() ? `/events/confirmed/${event.id}` : `/events/${event.id}`;
  return api<EventDto>(calendarPath(path, eventCalendar(event)), { method: 'PUT', body: JSON.stringify(patch) });
}

export async function deleteEvent(
  event: EventDto,
  opts?: {
    scope?: 'series' | 'occurrence';
    occurrenceStartAt?: string;
    expectedUpdatedAt?: string;
  }
): Promise<void> {
  const scope = opts?.scope;
  const occurrenceStartAt = opts?.occurrenceStartAt;
  const qs = new URLSearchParams();
  if (scope) qs.set('scope', scope);
  if (opts?.expectedUpdatedAt) qs.set('expectedUpdatedAt',opts.expectedUpdatedAt);
  if (occurrenceStartAt) qs.set('occurrenceStartAt', occurrenceStartAt);
  const path = opts?.expectedUpdatedAt && !isDesktop() ? `/events/confirmed/${event.id}` : `/events/${event.id}`;
  await api<void>(calendarPath(path, eventCalendar(event), qs), { method: 'DELETE' });
}

export async function listTags(webCalendarId: number | null = null): Promise<TagDto[]> {
  return api<TagDto[]>(calendarPath('/tags', webCalendarId));
}

export async function createTag(input: { name: string; color: string; sortOrder?: number }): Promise<TagDto> {
  return api<TagDto>('/tags', { method: 'POST', body: JSON.stringify(input) });
}

export async function updateTag(
  id: number,
  patch: { name?: string; color?: string; sortOrder?: number }
): Promise<TagDto> {
  return api<TagDto>(`/tags/${id}`, { method: 'PUT', body: JSON.stringify(patch) });
}

export async function deleteTag(id: number): Promise<void> {
  await api<void>(`/tags/${id}`, { method: 'DELETE' });
}

export async function listPersons(webCalendarId: number | null = null): Promise<PersonDto[]> {
  return api<PersonDto[]>(calendarPath('/persons', webCalendarId));
}

export async function createPerson(input: { name: string; color: string; sortOrder?: number }, webCalendarId: number | null = null): Promise<PersonDto> {
  return api<PersonDto>(calendarPath('/persons', webCalendarId), { method: 'POST', body: JSON.stringify(input) });
}

export async function updatePerson(
  id: number,
  patch: { name?: string; color?: string; sortOrder?: number },
  webCalendarId: number | null = null
): Promise<PersonDto> {
  return api<PersonDto>(calendarPath(`/persons/${id}`, webCalendarId), { method: 'PUT', body: JSON.stringify(patch) });
}

export async function deletePerson(id: number, webCalendarId: number | null = null): Promise<void> {
  await api<void>(calendarPath(`/persons/${id}`, webCalendarId), { method: 'DELETE' });
}

export type WeatherDto =
  | { ok: true; stale?: boolean; temp: number | null; code?: number | null; description: string | null; icon: string | null; city: string | null; fetchedAt: string }
  | { ok: false; error: string; fetchedAt: string; status?: number };

export async function fetchWeather(): Promise<WeatherDto> {
  return api<WeatherDto>('/weather');
}

export type ForecastDayDto = {
  date: string;
  tempMax: number | null;
  tempMin: number | null;
  code: number | null;
  description: string | null;
};

export type ForecastDto =
  | { ok: true; stale?: boolean; city: string | null; days: ForecastDayDto[]; fetchedAt: string }
  | { ok: false; error: string; fetchedAt: string; status?: number };

export async function fetchForecast(): Promise<ForecastDto> {
  return api<ForecastDto>('/weather/forecast');
}

export type LoginResponse = {
  token: string;
  user: { id: number; email: string; name: string; isAdmin: boolean; createdAt: string; updatedAt: string };
};

export async function login(email: string, password: string): Promise<LoginResponse> {
  return api<LoginResponse>('/auth/login', { method: 'POST', body: JSON.stringify({ email, password }) });
}

export async function register(email: string, name: string, password: string): Promise<LoginResponse> {
  return api<LoginResponse>('/auth/register', { method: 'POST', body: JSON.stringify({ email, name, password }) });
}

export type MeDto = {
  id: number;
  email: string;
  name: string;
  isAdmin: boolean;
  isSuperAdmin?: boolean;
  role: 'admin' | 'member' | string;
  calendarId: number | null;
  emailVerified?: boolean;
};

export async function fetchMe(): Promise<MeDto> {
  return api<MeDto>('/auth/me');
}

export async function requestPasswordReset(email: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/auth/request-password-reset', { method: 'POST', body: JSON.stringify({ email }) });
}

export async function resetPasswordWithToken(token: string, password: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/auth/reset-password', { method: 'POST', body: JSON.stringify({ token, password }) });
}

export async function verifyEmailWithToken(token: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/auth/verify-email', { method: 'POST', body: JSON.stringify({ token }) });
}

export async function requestEmailVerification(): Promise<{ ok: true }> {
  return api<{ ok: true }>('/auth/request-email-verification', { method: 'POST' });
}

export type UserDto = {
  id: number;
  email: string;
  name: string;
  isAdmin: boolean;
  role?: string;
  calendarId?: number | null;
  invited?: boolean;
  createdAt?: string;
  updatedAt?: string;
};

export async function listUsers(): Promise<UserDto[]> {
  return api<UserDto[]>('/users');
}

export type UserRosterDto = {
  id: number;
  email: string;
  name: string;
  isAdmin: boolean;
  role: string;
};

export async function listUserRoster(): Promise<UserRosterDto[]> {
  return api<UserRosterDto[]>('/users/roster');
}

export async function createUser(input: { email: string; name: string; password: string; isAdmin?: boolean }): Promise<UserDto> {
  return api<UserDto>('/users', { method: 'POST', body: JSON.stringify(input) });
}

export async function inviteUser(input: {
  email: string;
  name: string;
  isAdmin?: boolean;
}): Promise<{ ok: true; user: UserDto; mailSent: boolean; link: string }> {
  return api<{ ok: true; user: UserDto; mailSent: boolean; link: string }>('/users/invite', {
    method: 'POST',
    body: JSON.stringify(input)
  });
}

export async function createInviteLinkForUser(id: number): Promise<{ ok: true; link: string }> {
  return api<{ ok: true; link: string }>(`/users/${id}/invite-link`, { method: 'POST' });
}

export async function createCalendarInviteLink(): Promise<{ ok: true; link: string }> {
  return api<{ ok: true; link: string }>(`/users/calendar-invite-link`, { method: 'POST' });
}

export async function acceptCalendarInvite(
  token: string,
  input: { email: string; name: string; password: string }
): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/auth/accept-calendar-invite`, { method: 'POST', body: JSON.stringify({ token, ...input }) });
}

export async function acceptInvite(token: string, input: { name: string; password: string }): Promise<{ ok: true }> {
  return api<{ ok: true }>('/auth/accept-invite', { method: 'POST', body: JSON.stringify({ token, ...input }) });
}

export async function deleteUser(id: number): Promise<void> {
  await api<void>(`/users/${id}`, { method: 'DELETE' });
}

export async function resetUserPassword(id: number, newPassword: string): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/users/${id}/reset-password`, {
    method: 'POST',
    body: JSON.stringify({ password: newPassword })
  });
}

export type SettingsDto = {
  background: string | null;
  backgroundUrl: string | null;
  images: string[];
  recurringSuggestionsEnabled?: boolean;
  recurringSuggestionsWeekly?: boolean;
  recurringSuggestionsBiweekly?: boolean;
  recurringSuggestionsMonthly?: boolean;
  recurringSuggestionsBirthdays?: boolean;
  recurringSuggestionsDismissed?: string[];
  backgroundRotateEnabled?: boolean;
  backgroundAlpineCloudsEnabled?: boolean;
  backgroundAnimationMotif?: BackgroundMotif;
  backgroundLivingFieldEnabled?: boolean;
  backgroundLivingFieldAppearance?: FieldAppearance | null;
  backgroundRotateImages?: string[];
  weatherLocation?: string | null;
  holidaysEnabled?: boolean;
  todoEnabled?: boolean;
  hueEnabled?: boolean;
  newsEnabled?: boolean;
  scribbleEnabled?: boolean;
  scribbleStandbySeconds?: number;
  scribblePaperLook?: boolean;
  todoListName?: string | null;
  todoListNames?: string[];
  todoDefaultConnectionId?: number | null;
  newsFeeds?: NewsFeedId[];
  newsLinkTarget?: NewsLinkTarget;
  dataRefreshMs?: number | null;
  clockStyle?: ClockStyle;
};

export async function fetchSettings(): Promise<SettingsDto> {
  return api<SettingsDto>('/settings');
}

export async function fetchNews(): Promise<NewsResponseDto> {
  return api<NewsResponseDto>('/news');
}

export async function setNewsEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/news', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setScribbleEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/scribble', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setScribbleStandbySeconds(seconds: number): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/scribble/standby-seconds', { method: 'POST', body: JSON.stringify({ seconds }) });
}

export async function setScribblePaperLook(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/scribble/paper-look', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setClockStyle(style: ClockStyle): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/clock/style', { method: 'POST', body: JSON.stringify({ style }) });
}

export async function setTodoDefaultConnection(connectionId: number | null): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/todo/default-connection', {
    method: 'POST',
    body: JSON.stringify({ connectionId })
  });
}

export async function setBackground(filename: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/background', { method: 'POST', body: JSON.stringify({ filename }) });
}

export async function deleteBackgroundImage(filename: string): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/settings/background/${encodeURIComponent(filename)}`, { method: 'DELETE' });
}

export async function uploadBackground(file: File): Promise<{ filename: string; url: string }> {
  if (isDesktop()) return uploadDesktopBackground(file);
  const form = new FormData();
  form.append('file', file);
  return apiForm<{ filename: string; url: string }>('/settings/background/upload', form);
}

export async function setBackgroundRotateEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/background/rotate', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setBackgroundAlpineCloudsEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/background/alpine-clouds', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setBackgroundAnimationMotif(motif: BackgroundMotif): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/background/animation-motif', { method: 'POST', body: JSON.stringify({ motif }) });
}

export async function setBackgroundLivingFieldEnabled(enabled: boolean): Promise<{ ok: true }> {
  return desktopRequest('/settings/background/living-field', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setLivingFieldAppearance(appearance: FieldAppearance): Promise<{ok:true}> {
  return desktopRequest('/settings/background/living-field/appearance', {method:'POST', body:JSON.stringify({appearance})});
}

export async function setBackgroundRotateImages(images: string[]): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/background/rotate-images', { method: 'POST', body: JSON.stringify({ images }) });
}

export type RecurringSuggestionsOptions = {
  enabled?: boolean;
  weekly?: boolean;
  biweekly?: boolean;
  monthly?: boolean;
  birthdays?: boolean;
};

export async function setRecurringSuggestionsSettings(options: RecurringSuggestionsOptions): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/recurring-suggestions', { method: 'POST', body: JSON.stringify(options) });
}

/** @deprecated Use setRecurringSuggestionsSettings instead */
export async function setRecurringSuggestionsEnabled(enabled: boolean): Promise<{ ok: true }> {
  return setRecurringSuggestionsSettings({ enabled });
}

export async function dismissRecurringSuggestion(key: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/recurring-suggestions/dismiss', { method: 'POST', body: JSON.stringify({ key }) });
}

export function uploadBackgroundWithProgress(
  file: File,
  onProgress?: (loadedBytes: number, totalBytes: number) => void
): Promise<{ filename: string; url: string }> {
  const token = getToken();
  if (isDesktop()) return uploadDesktopBackground(file, onProgress);
  const url = `${API_BASE}/settings/background/upload`;

  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest();
    xhr.open('POST', url);
    if (token) xhr.setRequestHeader('Authorization', `Bearer ${token}`);

    xhr.upload.onprogress = (evt) => {
      if (!onProgress) return;
      if (evt.lengthComputable) onProgress(evt.loaded, evt.total);
    };

    xhr.onerror = () => reject(new Error('API network error'));

    xhr.onload = () => {
      const ok = xhr.status >= 200 && xhr.status < 300;
      if (!ok) {
        reject(new Error(`API ${xhr.status}: ${xhr.responseText || ''}`.trim()));
        return;
      }

      try {
        const parsed = JSON.parse(xhr.responseText) as { filename: string; url: string };
        resolve(parsed);
      } catch {
        reject(new Error('API invalid JSON'));
      }
    };

    const form = new FormData();
    form.append('file', file);
    xhr.send(form);
  });
}

export async function setWeatherLocation(location: string): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/weather', { method: 'POST', body: JSON.stringify({ location }) });
}

export async function setHolidaysEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/holidays', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setTodoEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/todo', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setHueEnabled(enabled: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/hue', { method: 'POST', body: JSON.stringify({ enabled }) });
}

export async function setTodoListNames(listNames: string[]): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/todo/list-names', { method: 'POST', body: JSON.stringify({ listNames }) });
}

export async function setNewsFeeds(feeds: NewsFeedId[]): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/news/feeds', { method: 'POST', body: JSON.stringify({ feeds }) });
}

export async function setNewsLinkTarget(target: NewsLinkTarget): Promise<{ ok: true }> {
  return api<{ ok: true }>('/settings/news/link-target', { method: 'POST', body: JSON.stringify({ target }) });
}

// ─────────────────────────────────────────────────────────────────────────────
// Scribble Notes
// ─────────────────────────────────────────────────────────────────────────────

export type ScribbleDto = {
  id: number;
  userId: number;
  imageData: string; // Base64 data URL
  text?: string | null;
  authorName: string | null;
  createdAt: string;
  expiresAt: string | null;
  pinned: boolean;
};

export type ScribblesResponseDto = {
  scribbles: ScribbleDto[];
  maxScribbles: number;
};

export async function fetchScribbles(): Promise<ScribblesResponseDto> {
  return api<ScribblesResponseDto>('/scribbles');
}

export function voiceRequest<T>(action: 'config' | 'check' | 'speak' | 'command' | 'live', init?: RequestInit) {
  return api<T>((isDesktop() ? '/desktop/voice/' : '/voice/') + action, init);
}

export function createVoiceTextNote(text: string) {
  return api<{scribble: ScribbleDto}>('/scribbles', {
    method:'POST', body:JSON.stringify({text})
  });
}

export async function createScribble(input: {
  imageData: string;
  authorName?: string;
  expiresInDays?: number;
}): Promise<{ scribble: ScribbleDto }> {
  return api<{ scribble: ScribbleDto }>('/scribbles', {
    method: 'POST',
    body: JSON.stringify(input),
  });
}

export async function deleteScribble(id: number): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/scribbles/${id}`, { method: 'DELETE' });
}

export async function pinScribble(id: number, pinned: boolean): Promise<{ ok: true }> {
  return api<{ ok: true }>(`/scribbles/${id}/pin`, {
    method: 'PATCH',
    body: JSON.stringify({ pinned }),
  });
}

export type HolidayDto = {
  date: string; // YYYY-MM-DD
  title: string;
};

export type HolidaysResponse =
  | { ok: true; enabled: false; location: string | null; stateName: string | null; stateCode: string | null; holidays: HolidayDto[] }
  | { ok: true; enabled: true; location: string | null; stateName: string | null; stateCode: string | null; holidays: HolidayDto[] };

export async function fetchHolidays(from: Date, to: Date): Promise<HolidaysResponse> {
  const qs = new URLSearchParams({ from: from.toISOString(), to: to.toISOString() });
  return api<HolidaysResponse>(`/holidays?${qs.toString()}`);
}
