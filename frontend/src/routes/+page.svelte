<script lang="ts">
  import { desktopRequest, isDesktop } from '$lib/desktop';
  import { onDestroy, onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { fade, fly } from 'svelte/transition';
  import Clock from '$lib/components/Clock.svelte';
  import WeatherWidget from '$lib/components/WeatherWidget.svelte';
  import TodoWidget from '$lib/components/TodoWidget.svelte';
  import ForecastWidget from '$lib/components/ForecastWidget.svelte';
  import { getWeatherBannerStyle, type WeatherBannerStyle } from '$lib/weatherBanner';
  import DesktopMusicWidget from '$lib/components/DesktopMusicWidget.svelte';
  import LivingFieldProperties from '$lib/components/settings/LivingFieldProperties.svelte';
  import { fieldAppearance, fieldTextTone, type FieldAppearance } from '$lib/livingField/appearance';
  import { setLivingFieldAppearance } from '$lib/api';
  import { pickPlannerBackground, rotatingPhotos } from '$lib/planner/preferences';
  import type { PageData } from './$types';
  import { toDateInputValue } from '$lib/planner/quickAdd';
  import DashboardBackground from '$lib/components/DashboardBackground.svelte';
  import ScribbleContent from '$lib/components/ScribbleContent.svelte';
  import WeekPlanner from '$lib/components/WeekPlanner.svelte';
  import ReadOnlyEventSheet from '$lib/components/ReadOnlyEventSheet.svelte';
  import MinimalWeek from '$lib/components/MinimalWeek.svelte';
  import VoiceAssistant from '$lib/components/VoiceAssistant.svelte';
  import AddEventModal from '$lib/components/AddEventModal.svelte';
  import HueControlModal from '$lib/components/HueControlModal.svelte';
  import RecurringEditChoiceModal, { type RecurringEditScope } from '$lib/components/RecurringEditChoiceModal.svelte';
  import {
    fetchEvents,
    fetchHolidays,
    fetchNews,
    fetchScribbles,
    fetchHueLights,
    setHueLightState,
    fetchHueRooms,
    setHueRoomState,
    type HolidayDto,
    type EventDto,
    type HueLightDto,
    type HueRoomDto,
    type NewsItemDto,
    type ScribbleDto,
    type TagColorKey,
    getStoredToken,
    fetchOutlookStatus,
  } from '$lib/api';
  import { getEdgePlayerWidgetEnabledFromStorage } from '$lib/edge';
  import { getDashboardBgDimmingFromStorage, DASHBOARD_BG_DIMMING_DEFAULT } from '$lib/dashboard';
  import { heosPlaybackStatus } from '$lib/stores/heosPlayback';
  import { normalizeClockStyle, type ClockStyle } from '$lib/clockStyle';
  import { getLoginRedirectPath, resolveStoredUser } from '$lib/auth';

  export let data: PageData;
  let now = new Date();
  let selectedDate = new Date();
  let events: EventDto[] = [];
  $: backgroundUrl = data.settings ? pickPlannerBackground(data.settings, data.fallback) : data.fallback;
  let displayedPhoto = '';
  $: backgroundLivingFieldEnabled = isDesktop() && data.settings?.backgroundLivingFieldEnabled === true;
  $: appearance = fieldAppearance(data.settings?.backgroundLivingFieldAppearance);
  $: photoRotation = data.settings ? rotatingPhotos(data.settings) : [];
  let editField = false;
  let photoTone: 'light'|'dark' = 'light';
  let tone: 'light' | 'dark' = 'light';

  let clockStyle: ClockStyle = 'modern';

  let upcomingMode = false;
  let standbyMode = false;
  let voiceProfileId = '';
  let voiceConfigured = false;
  let voiceActive = false;

  let musicWidgetEnabled = false;
  let dashboardBgDimming = DASHBOARD_BG_DIMMING_DEFAULT;
  let weatherBannerStyle: WeatherBannerStyle = getWeatherBannerStyle();

  const STANDBY_TRANSITION_MS = 700;
  let standbyTransitioning = false;
  let standbyOverlayVisible = false;
  let standbySwitchTimer: ReturnType<typeof setTimeout> | null = null;
  let standbyUnlockTimer: ReturnType<typeof setTimeout> | null = null;

  let holidaysEnabled = false;
  let todoEnabled = true;
  let newsEnabled = false;
  let newsLinkTarget: import('$lib/api').NewsLinkTarget = 'same';
  let holidays: HolidayDto[] = [];

  let outlookConnected = false;
  let hueEnabled = false;
  let hueModalOpen = false;
  let hueLights: HueLightDto[] = [];
  let hueRooms: HueRoomDto[] = [];
  let hueLoading = false;
  let hueError: string | null = null;
  let scribbleEnabled = false;

  let scribbleStandbySeconds = 20;
  let scribblePaperLook = true;
  let standbyScribbles: ScribbleDto[] = [];
  let standbyScribbleIndex = 0;
  let standbyScribbleRotateInterval: ReturnType<typeof setInterval> | null = null;

  let recurringSuggestionsEnabled = false;
  let recurringSuggestionsWeekly = true;
  let recurringSuggestionsBiweekly = true;
  let recurringSuggestionsMonthly = true;
  let recurringSuggestionsBirthdays = true;

  async function loadStandbyScribbles() {
    try {
      const r = await fetchScribbles();
      standbyScribbles = (r.scribbles ?? []).slice(0, 5);
      standbyScribbleIndex = 0;
    } catch {
      standbyScribbles = [];
      standbyScribbleIndex = 0;
    }
  }

  function clearStandbyScribbleRotation() {
    if (standbyScribbleRotateInterval) clearInterval(standbyScribbleRotateInterval);
    standbyScribbleRotateInterval = null;
    if (standbyScribbleRefreshInterval) clearInterval(standbyScribbleRefreshInterval);
    standbyScribbleRefreshInterval = null;
  }

  let standbyScribbleRefreshInterval: ReturnType<typeof setInterval> | null = null;

  function startStandbyScribbleRotation() {
    clearStandbyScribbleRotation();
    if (!scribbleEnabled) return;
    const seconds = Math.max(5, Math.min(300, Math.round(Number(scribbleStandbySeconds) || 20)));
    if (standbyScribbles.length === 0) {
      void loadStandbyScribbles();
    }

    // Rotation interval for switching between scribbles
    standbyScribbleRotateInterval = setInterval(() => {
      if (standbyScribbles.length <= 1) return;
      standbyScribbleIndex = (standbyScribbleIndex + 1) % standbyScribbles.length;
    }, seconds * 1000);

    // Refresh interval to sync with backend (every 30 seconds)
    standbyScribbleRefreshInterval = setInterval(async () => {
      const oldLength = standbyScribbles.length;
      await loadStandbyScribbles();
      // Adjust index if current index is out of bounds after refresh
      if (standbyScribbleIndex >= standbyScribbles.length && standbyScribbles.length > 0) {
        standbyScribbleIndex = 0;
      }
    }, 30_000);
  }


  let standbyNewsItems: NewsItemDto[] = [];
  let standbyNewsIndex = 0;
  let standbyNewsLoading = false;
  let standbyNewsMultiSource = false;
  let standbyNewsRotateInterval: ReturnType<typeof setInterval> | null = null;
  let standbyNewsRotationKey = '';
  let standbyNewsRefreshInterval: ReturnType<typeof setInterval> | null = null;

  const NEWS_CACHE_KEY = 'dashbo_news_cache_v1';
  const NEWS_CACHE_TTL_MS = 5 * 60 * 1000;

  function recomputeStandbyNewsMultiSource(items: NewsItemDto[]) {
    try {
      const srcs = new Set((items ?? []).map((it: any) => (typeof it?.source === 'string' ? it.source : null)).filter(Boolean));
      standbyNewsMultiSource = srcs.size > 1;
    } catch {
      standbyNewsMultiSource = false;
    }
  }

  function newsSourceLabel(id: any): string {
    const s = typeof id === 'string' ? id.toLowerCase() : '';
    if (s === 'guardian') return 'Guardian';
    if (s === 'newyorker') return 'New Yorker';
    if (s === 'sz') return 'SZ';
    if (s === 'zeit') return 'ZEIT';
    return '';
  }

  function loadNewsFromCache(): boolean {
    if (isDesktop() || typeof localStorage === 'undefined') return false;
    try {
      const raw = localStorage.getItem(NEWS_CACHE_KEY);
      if (!raw) return false;
      const parsed = JSON.parse(raw) as { at?: number; items?: NewsItemDto[] };
      const at = typeof parsed?.at === 'number' ? parsed.at : 0;
      const isFresh = at > 0 && Date.now() - at <= NEWS_CACHE_TTL_MS;
      if (!isFresh || !Array.isArray(parsed?.items)) return false;
      standbyNewsItems = parsed.items.slice(0, 8);
      recomputeStandbyNewsMultiSource(standbyNewsItems);
      return standbyNewsItems.length > 0;
    } catch {
      return false;
    }
  }

  async function loadNews() {
    standbyNewsLoading = true;
    try {
      const r = await fetchNews();
      standbyNewsItems = (r.items ?? []).slice(0, 8);
      recomputeStandbyNewsMultiSource(standbyNewsItems);

      if (!isDesktop() && typeof localStorage !== 'undefined') {
        try {
          localStorage.setItem(NEWS_CACHE_KEY, JSON.stringify({ at: Date.now(), items: standbyNewsItems }));
        } catch {
          // ignore
        }
      }
    } catch {
      standbyNewsItems = [];
      standbyNewsMultiSource = false;
    } finally {
      standbyNewsLoading = false;
    }
  }

  async function loadHueLights() {
    if (!hueEnabled) {
      hueLights = [];
      hueRooms = [];
      hueError = null;
      return;
    }

    hueLoading = true;
    hueError = null;
    try {
      const [lightsData, roomsData] = await Promise.all([
        fetchHueLights(),
        fetchHueRooms()
      ]);
      hueLights = Array.isArray(lightsData?.lights) ? lightsData.lights : [];
      hueRooms = Array.isArray(roomsData?.rooms) ? roomsData.rooms : [];
    } catch (err: any) {
      hueError = err?.message || 'Hue konnte nicht geladen werden.';
      hueLights = [];
      hueRooms = [];
    } finally {
      hueLoading = false;
    }
  }

  function openHueModal() {
    if (!hueEnabled) return;
    hueModalOpen = true;
    void loadHueLights();
  }

  async function updateHueLight(id: string, input: { on?: boolean; brightness?: number; hexColor?: string }) {
    // Optimistic update – patch local lights array immediately so the UI stays stable
    hueLights = hueLights.map((l) => {
      if (l.id !== id) return l;
      const patched = { ...l };
      if (input.on !== undefined) patched.on = input.on;
      if (input.brightness !== undefined) patched.brightness = input.brightness;
      if (input.hexColor !== undefined) patched.colorHex = input.hexColor;
      return patched;
    });
    try {
      await setHueLightState(id, input);
      // Background refresh to sync real state (no loading flash)
      const data = await fetchHueLights();
      if (Array.isArray(data?.lights)) hueLights = data.lights;
    } catch (err: any) {
      await loadHueLights();
      hueError = err?.message || 'Lampe konnte nicht aktualisiert werden.';
    }
  }

  async function updateHueRoom(groupedLightId: string, input: { on?: boolean; brightness?: number }) {
    // Optimistic update
    hueRooms = hueRooms.map((r) => {
      if (r.groupedLightId !== groupedLightId) return r;
      const patched = { ...r };
      if (input.on !== undefined) patched.on = input.on;
      if (input.brightness !== undefined) patched.brightness = input.brightness;
      return patched;
    });
    try {
      await setHueRoomState(groupedLightId, input);
      // Background refresh to sync real state
      const [roomsData, lightsData] = await Promise.all([fetchHueRooms(), fetchHueLights()]);
      if (Array.isArray(roomsData?.rooms)) hueRooms = roomsData.rooms;
      if (Array.isArray(lightsData?.lights)) hueLights = lightsData.lights;
    } catch (err: any) {
      await loadHueLights();
      hueError = err?.message || 'Zimmer konnte nicht aktualisiert werden.';
    }
  }

  async function turnAllLightsOff() {
    const active = hueLights.filter(light=>light.on);
    const results = await Promise.allSettled(active.map(light=>setHueLightState(light.id,{on:false})));
    await loadHueLights();
    const failed = active.filter((_,index)=>results[index].status==='rejected');
    if (failed.length) hueError = 'Ausschalten fehlgeschlagen: '+failed.map(light=>light.name).join(', ');
  }

  function loadLocalWidgetToggles() {
    try {
      musicWidgetEnabled = isDesktop() ? localStorage.getItem('dashbo_muso_enabled') !== '0' : getEdgePlayerWidgetEnabledFromStorage();
      dashboardBgDimming = getDashboardBgDimmingFromStorage();
      weatherBannerStyle = getWeatherBannerStyle();
    } catch {
      musicWidgetEnabled = false;
      dashboardBgDimming = DASHBOARD_BG_DIMMING_DEFAULT;
    }
  }


  function startNewsRefresh(enabled: boolean) {
    if (standbyNewsRefreshInterval) {
      clearInterval(standbyNewsRefreshInterval);
      standbyNewsRefreshInterval = null;
    }
    if (!enabled) return;
    standbyNewsRefreshInterval = setInterval(() => void loadNews(), 10 * 60 * 1000);
  }

  let standbyTimer: ReturnType<typeof setTimeout> | null = null;
  const STANDBY_IDLE_MS = 10 * 60 * 1000;

  const STANDBY_PAGE_SIZE = 4;
  const STANDBY_PAGE_MS = 10_000;
  const STANDBY_NEWS_MS = 10_000;

  let dataRefreshMs = 60_000;
  let dataRefreshInterval: ReturnType<typeof setInterval> | null = null;

  let standbyPageIndex = 0;
  let standbyRotateInterval: ReturnType<typeof setInterval> | null = null;
  let standbyRotationKey = '';

  let showAddEventModal = false;
  let eventToEdit: EventDto | null = null;
  let editScope: RecurringEditScope = 'series';
  let editOccurrenceStartAt: string | null = null;

  let recurringEditChoiceOpen = false;
  let recurringEditChoiceEvent: EventDto | null = null;
  let plannerOpen = false;
  $: dimming = dashboardBgDimming / 100;
  $: overlayLeft = tone === 'dark' ? 0.10 + dimming * 0.25 : 0.12 + dimming * 0.28;
  $: overlayRight = tone === 'dark' ? 0.15 + dimming * 0.35 : 0.18 + dimming * 0.35;
  $: overlayRgb = tone === 'dark' ? '255,255,255' : '0,0,0';
  $: bgOverlay = `linear-gradient(to right, rgba(${overlayRgb},${overlayLeft.toFixed(2)}), rgba(${overlayRgb},${overlayRight.toFixed(2)}))`;
  $: captionTint = (tone === 'dark' ? 1 : -1) * (overlayLeft + overlayRight) / 2;

  $: bgFilter = tone === 'dark' ? 'brightness(1.03) contrast(0.96)' : 'brightness(0.97) contrast(1.02)';

  function openAddEventModal() {
    eventToEdit = null;
    editScope = 'series';
    editOccurrenceStartAt = null;
    showAddEventModal = true;
  }

  function openPlanner() {
    plannerOpen = true;
  }

  function closePlanner() {
    plannerOpen = false;
  }

  let readOnlyEvent: EventDto | null = null;
  function openEditEventModal(e: EventDto) {
    if (e.source === 'outlook') {
      readOnlyEvent = e;
      return;
    }

    // For recurring events, ask whether to edit series or occurrence.
    if (e.recurrence?.freq) {
      recurringEditChoiceEvent = e;
      recurringEditChoiceOpen = true;
      return;
    }

    // keep UI in sync with the clicked occurrence day
    onSelect(new Date(e.startAt));
    editScope = 'series';
    editOccurrenceStartAt = null;
    eventToEdit = e;
    showAddEventModal = true;
  }

  function closeRecurringEditChoice() {
    recurringEditChoiceOpen = false;
    recurringEditChoiceEvent = null;
  }

  function chooseRecurringEdit(scope: RecurringEditScope) {
    const e = recurringEditChoiceEvent;
    closeRecurringEditChoice();
    if (!e) return;
    if (e.source === 'outlook') return;

    // keep UI in sync with the clicked occurrence day
    onSelect(new Date(e.startAt));
    editScope = scope;
    editOccurrenceStartAt = scope === 'occurrence' ? e.startAt : null;
    eventToEdit = e;
    showAddEventModal = true;
  }

  function closeAddEventModal() {
    showAddEventModal = false;
    eventToEdit = null;
    editScope = 'series';
    editOccurrenceStartAt = null;
  }

  function exitStandby() {
    if (standbyMode) {
      transitionFromStandby();
      return;
    }
    if (upcomingMode) {
      transitionFromUpcoming();
    }
  }

  function clearStandbyTransitionTimers() {
    if (standbySwitchTimer) clearTimeout(standbySwitchTimer);
    if (standbyUnlockTimer) clearTimeout(standbyUnlockTimer);
    standbySwitchTimer = null;
    standbyUnlockTimer = null;
  }

  function transitionToStandby() {
    if (standbyTransitioning || standbyMode) return;
    standbyTransitioning = true;
    standbyOverlayVisible = true;
    clearStandbyTransitionTimers();

    standbySwitchTimer = setTimeout(() => {
      standbyMode = true;
      upcomingMode = true;
      void loadEvents();
      if (newsEnabled) void loadNews();
      if (scribbleEnabled) void loadStandbyScribbles();
      if (hueEnabled) void loadHueLights();
      standbyOverlayVisible = false;
      standbySwitchTimer = null;
    }, STANDBY_TRANSITION_MS);

    standbyUnlockTimer = setTimeout(() => {
      standbyTransitioning = false;
      standbyUnlockTimer = null;
    }, STANDBY_TRANSITION_MS * 2 + 30);
  }

  function transitionFromStandby() {
    if (standbyTransitioning || !standbyMode) return;
    standbyTransitioning = true;
    standbyOverlayVisible = true;
    clearStandbyTransitionTimers();

    standbySwitchTimer = setTimeout(() => {
      standbyMode = false;
      upcomingMode = false;
      void loadEvents();
      standbyOverlayVisible = false;
      standbySwitchTimer = null;
    }, STANDBY_TRANSITION_MS);

    standbyUnlockTimer = setTimeout(() => {
      standbyTransitioning = false;
      standbyUnlockTimer = null;
    }, STANDBY_TRANSITION_MS * 2 + 30);
  }

  function transitionFromUpcoming() {
    if (standbyTransitioning || !upcomingMode || standbyMode) return;
    standbyTransitioning = true;
    standbyOverlayVisible = true;
    clearStandbyTransitionTimers();

    standbySwitchTimer = setTimeout(() => {
      upcomingMode = false;
      void loadEvents();
      standbyOverlayVisible = false;
      standbySwitchTimer = null;
    }, STANDBY_TRANSITION_MS);

    standbyUnlockTimer = setTimeout(() => {
      standbyTransitioning = false;
      standbyUnlockTimer = null;
    }, STANDBY_TRANSITION_MS * 2 + 30);
  }

  function scheduleStandby() {
    if (standbyTimer) clearTimeout(standbyTimer);
    // Only auto-standby when in month/week (not already standby)
    if (!standbyMode && !upcomingMode) {
      standbyTimer = setTimeout(() => {
        transitionToStandby();
      }, STANDBY_IDLE_MS);
    }
  }

  function onUserActivity() {
    scheduleStandby();
  }

  $: showUpcomingStandby = upcomingMode && !standbyMode;
  $: if (showUpcomingStandby && scribbleEnabled) {
    startStandbyScribbleRotation();
  } else {
    clearStandbyScribbleRotation();
  }

  const dotBg: Record<TagColorKey, string> = {
    fuchsia: 'bg-fuchsia-500',
    cyan: 'bg-cyan-400',
    emerald: 'bg-emerald-400',
    amber: 'bg-amber-400',
    rose: 'bg-rose-400',
    violet: 'bg-violet-400',
    sky: 'bg-sky-400',
    lime: 'bg-lime-400'
  };

  const hexRe = /^#[0-9a-fA-F]{6}$/;
  function isHexColor(value: unknown): value is string {
    return typeof value === 'string' && hexRe.test(value);
  }

  const textFg: Record<TagColorKey, string> = {
    fuchsia: 'text-fuchsia-300',
    cyan: 'text-cyan-300',
    emerald: 'text-emerald-300',
    amber: 'text-amber-200',
    rose: 'text-rose-300',
    violet: 'text-violet-300',
    sky: 'text-sky-300',
    lime: 'text-lime-300'
  };

  const MONTH_ABBR = ['JAN','FEB','MÄR','APR','MAI','JUN','JUL','AUG','SEP','OKT','NOV','DEZ'];
  function monthKey(iso: string) {
    const d = new Date(iso);
    return d.getFullYear() * 100 + d.getMonth();
  }
  function monthAbbr(iso: string) {
    return MONTH_ABBR[new Date(iso).getMonth()];
  }

  function fmtUpcomingDate(iso: string) {
    const d = new Date(iso);
    return d.toLocaleDateString('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit' });
  }

  function fmtTime(iso: string) {
    const d = new Date(iso);
    return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit' });
  }

  function fmtTimeRange(startIso: string, endIso: string | null) {
    const start = fmtTime(startIso);
    if (endIso) return `${start} - ${fmtTime(endIso)} Uhr`;
    return `${start} Uhr`;
  }

  $: upcomingEvents = (() => {
    const now = new Date();
    return events
      .filter((e) => {
        const s = new Date(e.startAt);
        const end = e.endAt ? new Date(e.endAt) : null;
        return s >= now || (end && end >= now);
      })
      .sort((a, b) => new Date(a.startAt).getTime() - new Date(b.startAt).getTime());
  })();

  function chunk<T>(arr: T[], size: number): T[][] {
    if (size <= 0) return [arr.slice()];
    const out: T[][] = [];
    for (let i = 0; i < arr.length; i += size) out.push(arr.slice(i, i + size));
    return out;
  }

  $: standbyPages = chunk(upcomingEvents, STANDBY_PAGE_SIZE);

  $: {
    const key = `${upcomingMode}:${standbyPages.length}`;
    if (key !== standbyRotationKey) {
      standbyRotationKey = key;
      standbyPageIndex = 0;
      if (standbyRotateInterval) {
        clearInterval(standbyRotateInterval);
        standbyRotateInterval = null;
      }

      if (upcomingMode && standbyPages.length > 1) {
        standbyRotateInterval = setInterval(() => {
          standbyPageIndex = (standbyPageIndex + 1) % standbyPages.length;
        }, STANDBY_PAGE_MS);
      }
    }
  }

  $: {
    const showStandbyNews = (standbyMode || upcomingMode) && newsEnabled;
    const key = `${showStandbyNews}:${standbyNewsItems.length}`;
    if (key !== standbyNewsRotationKey) {
      standbyNewsRotationKey = key;
      standbyNewsIndex = 0;

      if (standbyNewsRotateInterval) {
        clearInterval(standbyNewsRotateInterval);
        standbyNewsRotateInterval = null;
      }

      if (showStandbyNews && standbyNewsItems.length > 1) {
        standbyNewsRotateInterval = setInterval(() => {
          standbyNewsIndex = (standbyNewsIndex + 1) % standbyNewsItems.length;
        }, STANDBY_NEWS_MS);
      }
    }
  }

  $: {
    // When standby starts, make sure news is actually loaded.
    // (At page load, the cache may not exist yet because the dashboard widget writes it later.)
    if (standbyMode && newsEnabled && standbyNewsItems.length === 0 && !standbyNewsLoading) {
      loadNewsFromCache();
      if (standbyNewsItems.length === 0) void loadNews();
    }
  }

  onDestroy(() => {
    clearStandbyTransitionTimers();
    clearStandbyScribbleRotation();
    if (standbyRotateInterval) clearInterval(standbyRotateInterval);
    if (standbyNewsRotateInterval) clearInterval(standbyNewsRotateInterval);
    if (standbyNewsRefreshInterval) clearInterval(standbyNewsRefreshInterval);
    if (dataRefreshInterval) clearInterval(dataRefreshInterval);
  });

  function mondayStart(d: Date) {
    const x = new Date(d);
    x.setHours(0, 0, 0, 0);
    const offset = (x.getDay() + 6) % 7; // Monday=0
    x.setDate(x.getDate() - offset);
    return x;
  }

  function endOfDay(d: Date) {
    const x = new Date(d);
    x.setHours(23, 59, 59, 999);
    return x;
  }

  $: tone = backgroundLivingFieldEnabled && !appearance.overlay ? fieldTextTone(appearance.base) : photoTone;
  function photoChanged(url:string, sampledTone?:'light'|'dark') {
    displayedPhoto = url;
    if (sampledTone) photoTone = sampledTone;
  }
  async function saveField(value: FieldAppearance) {
    await setLivingFieldAppearance(value);
    appearance = value;
    editField = false;
  }

  let eventRequest = 0;
  let holidayRequest = 0;

  function visibleRange() {
    if (upcomingMode) {
      const start = new Date();
      start.setHours(0,0,0,0);
      const end = new Date(start);
      end.setDate(end.getDate() + 90);
      return [start,endOfDay(end)] as const;
    }
    const start = mondayStart(selectedDate);
    return [start, endOfDay(new Date(start.getFullYear(), start.getMonth(), start.getDate() + 6))] as const;
  }

  async function loadEvents(opts?: { includeHolidays?: boolean }) {
    const id = ++eventRequest;
    const [start,end] = visibleRange();
    const loadHolidays = holidaysEnabled && opts?.includeHolidays !== false;
    const holidayId = loadHolidays || !holidaysEnabled ? ++holidayRequest : holidayRequest;
    if (!holidaysEnabled) holidays = [];
    const eventLoad = fetchEvents(start,end).then(result => {
      if (id === eventRequest) events = result;
    }).catch(error => {
      console.error(error);
      if (id === eventRequest) events = [];
    });
    const holidayLoad = loadHolidays && fetchHolidays(start,end).then(result => {
      if (holidayId === holidayRequest) holidays = result.ok && result.enabled ? result.holidays : [];
    }).catch(error => {
      console.error(error);
      if (holidayId === holidayRequest) holidays = [];
    });
    await Promise.all([eventLoad,holidayLoad]);
  }

  function onSelect(date: Date) {
    selectedDate = date;
    if (!upcomingMode) void loadEvents();
  }

  function jumpToToday() {
    const today = new Date();
    onSelect(new Date(today.getFullYear(), today.getMonth(), today.getDate()));
  }

  onMount(() => {
    const minute = setInterval(() => {
      const current = new Date();
      if (current.toDateString() !== now.toDateString() && selectedDate.toDateString() === now.toDateString()) jumpToToday();
      now = current;
    }, 30_000);
    const refresh = () => { void loadEvents({ includeHolidays: false }); };
    window.addEventListener('dashbo:calendar-created', refresh);
    const refreshLights = () => { if (hueEnabled) void loadHueLights(); };
    window.addEventListener('dashbo:hue-changed', refreshLights);
    const refreshNotes = () => { if (scribbleEnabled) void loadStandbyScribbles(); };
    window.addEventListener('scribbles-changed', refreshNotes);
    return () => {
      clearInterval(minute);
      window.removeEventListener('scribbles-changed', refreshNotes);
      window.removeEventListener('dashbo:calendar-created', refresh);
      window.removeEventListener('dashbo:hue-changed', refreshLights);
    };
  });

  onMount(() => {
    void (async () => {
      const session = getStoredToken();
      const me = await resolveStoredUser();
      if (!me) {
        await goto(getLoginRedirectPath('/'));
        return;
      }
      if (session !== getStoredToken()) return;
      voiceProfileId = String(me.id);
      if (isDesktop()) {
        void desktopRequest<{configured: boolean}>('/desktop/voice/config')
          .then(config => { voiceConfigured = session === getStoredToken() && config.configured; })
          .catch(() => { voiceConfigured = false; });
      }

      loadLocalWidgetToggles();

      loadNewsFromCache();

      void loadEvents();

      // Auto-refresh events; holidays only on explicit refresh/manual reload.
      const startRefreshInterval = () => {
        if (dataRefreshInterval) clearInterval(dataRefreshInterval);
        dataRefreshInterval = setInterval(() => {
          void loadEvents({ includeHolidays: false });
        }, Math.max(5_000, Number(dataRefreshMs) || 60_000));
      };

      startRefreshInterval();
      try {
        const s = data.settings;
        if (!s) return;
        clockStyle = normalizeClockStyle((s as any)?.clockStyle);
        hueEnabled = Boolean((s as any)?.hueEnabled);

        recurringSuggestionsEnabled = Boolean((s as any)?.recurringSuggestionsEnabled);
        recurringSuggestionsWeekly = (s as any)?.recurringSuggestionsWeekly !== false;
        recurringSuggestionsBiweekly = (s as any)?.recurringSuggestionsBiweekly !== false;
        recurringSuggestionsMonthly = (s as any)?.recurringSuggestionsMonthly !== false;
        recurringSuggestionsBirthdays = (s as any)?.recurringSuggestionsBirthdays !== false;

        try {
          const st = await fetchOutlookStatus();
          outlookConnected = Boolean(st?.connected);
        } catch {
          outlookConnected = false;
        }

        if (typeof s?.dataRefreshMs === 'number' && Number.isFinite(s.dataRefreshMs) && s.dataRefreshMs > 0) {
          dataRefreshMs = s.dataRefreshMs;
          startRefreshInterval();
        }

        const nextHolidaysEnabled = Boolean(s.holidaysEnabled);
        const holidaysChanged = nextHolidaysEnabled !== holidaysEnabled;
        holidaysEnabled = nextHolidaysEnabled;

        const nextTodoEnabled = s.todoEnabled !== false;
        const todoChanged = nextTodoEnabled !== todoEnabled;
        todoEnabled = nextTodoEnabled;

        const nextNewsEnabled = Boolean(s.newsEnabled);
        const newsChanged = nextNewsEnabled !== newsEnabled;
        newsEnabled = nextNewsEnabled;
        newsLinkTarget = s.newsLinkTarget === 'external' ? 'external' : 'same';

        const nextScribbleEnabled = s.scribbleEnabled !== false;
        scribbleEnabled = nextScribbleEnabled;
        const nextScribbleStandbySeconds = Number.isFinite(Number((s as any)?.scribbleStandbySeconds))
          ? Number((s as any)?.scribbleStandbySeconds)
          : 20;
        scribbleStandbySeconds = nextScribbleStandbySeconds;
        scribblePaperLook = (s as any)?.scribblePaperLook !== false;

        if (nextNewsEnabled) {
          void loadNews();
        } else {
          standbyNewsItems = [];
        }
        startNewsRefresh(nextNewsEnabled);

        // If holidays/todo/news setting changed (or first load), reload to reflect immediately.
        if (holidaysChanged || todoChanged || newsChanged) void loadEvents();
        if (hueEnabled) void loadHueLights();
      } catch (error) {
        console.error(error);
      }
    })();

    // start in normal view, but enable auto-standby after inactivity
    scheduleStandby();

    const events: Array<keyof WindowEventMap> = ['mousemove', 'mousedown', 'touchstart', 'keydown', 'wheel'];
    for (const ev of events) window.addEventListener(ev, onUserActivity, { passive: true });

    return () => {
      if (standbyTimer) clearTimeout(standbyTimer);
      for (const ev of events) window.removeEventListener(ev, onUserActivity);
      if (dataRefreshInterval) {
        clearInterval(dataRefreshInterval);
        dataRefreshInterval = null;
      }
    };
  });
</script>

<svelte:window on:click|capture={(event) => {
  if (backgroundLivingFieldEnabled && !standbyMode && !upcomingMode && !plannerOpen && !editField && event.target instanceof Element && event.target.matches('[data-field-surface]')) {
    editField = true;
    return;
  }
  if ((standbyMode || upcomingMode) && !(event.target instanceof Element && event.target.closest('[data-muso-widget], [data-voice-field]'))) exitStandby();
}} />

<div class="h-screen overflow-hidden relative bg-black" class:living-field-active={backgroundLivingFieldEnabled && tone === 'dark'}>
  <DashboardBackground livingField={backgroundLivingFieldEnabled} imageUrl={backgroundUrl} rotation={photoRotation} {appearance} onPhotoChanged={photoChanged} overlay={bgOverlay} {captionTint} filter={bgFilter} animatePhoto />

  {#if editField}
    <LivingFieldProperties {appearance} imageUrl={appearance.overlay ? displayedPhoto : (photoRotation[0] ?? backgroundUrl)} onClose={() => editField = false} onSave={saveField} />
  {/if}
  {#if backgroundLivingFieldEnabled && !standbyMode && !upcomingMode && !plannerOpen}
    <button class="field-shortcut" type="button" on:click={() => editField = true}>Living Field anpassen</button>
  {/if}
  {#if standbyOverlayVisible}
    <!-- svelte-ignore a11y_no_static_element_interactions a11y_click_events_have_key_events -->
    <div
      class="absolute inset-0 z-40 bg-black"
      in:fade={{ duration: STANDBY_TRANSITION_MS }}
      out:fade={{ duration: STANDBY_TRANSITION_MS }}
      on:click|stopPropagation={() => {
        /* swallow clicks during transition */
      }}
    ></div>
  {/if}

  {#if !upcomingMode && !standbyMode}
    <div class="relative z-10 h-full">
      <MinimalWeek {now} {selectedDate} {events} {holidays} {dotBg} {todoEnabled} {hueEnabled}
        musicEnabled={musicWidgetEnabled} {onSelect}
        onToday={jumpToToday} onCreate={openAddEventModal} onEdit={openEditEventModal} onHue={openHueModal} onPlanner={openPlanner}>
        <WeatherWidget slot="weather" minimal bannerStyle={weatherBannerStyle}/>
        <ForecastWidget slot="forecast" bannerStyle={weatherBannerStyle}/>
        <TodoWidget slot="tasks" variant="plain" detailed minimal/>
      </MinimalWeek>
    </div>
  {:else}
  <div data-field-surface class={`relative z-10 h-screen overflow-hidden ${tone === 'dark' ? 'dashboard-tone-dark text-zinc-900' : 'dashboard-tone-light text-white'}`}>
    <div class="relative h-full min-w-0 overflow-hidden">
        <div class="standby-layout" in:fly={{ x: standbyMode ? 0 : 120, duration: standbyMode ? 0 : 220 }}>
          <div class="standby-widgets hover-scroll">
            <div class="standby-weather-tasks">
              <div class="min-w-0 text-white">
                <ForecastWidget compact standby bannerStyle={weatherBannerStyle} />
              </div>
              {#if todoEnabled}
                <div class="min-w-0 px-3 text-white">
                  <TodoWidget variant="plain" showAddButton={false} compact={true} />
                </div>
              {/if}
            </div>

            {#if scribbleEnabled && standbyScribbles.length > 0}
              {@const note = standbyScribbles[standbyScribbleIndex]}
              <div class="standby-note-stack" class:paper={scribblePaperLook}>
                {#key note.id}
                  <figure class={scribblePaperLook ? 'scribble-paper-bg' : 'rounded-2xl bg-white/5 p-2 text-white/60 shadow-lg backdrop-blur-md'}
                    transition:fade={{ duration: 300 }}>
                    <div class:print-window={scribblePaperLook}>
                      <ScribbleContent {note} size={scribblePaperLook ? 'block w-full aspect-[480/345] bg-white text-xl' : 'w-full aspect-square rounded-lg text-xl'} />
                    </div>
                    {#if note.authorName}
                      <figcaption class="truncate text-center" title={note.authorName}>{note.authorName}</figcaption>
                    {/if}
                  </figure>
                {/key}
              </div>
            {/if}

            {#if !isDesktop() && musicWidgetEnabled && $heosPlaybackStatus.isExternal}
              <div class="standby-music mt-10 mb-6 hidden md:block">
                <div class="flex items-center gap-5">
                  <div class="relative w-28 h-28 overflow-hidden rounded-lg shadow-2xl shadow-black/50 shrink-0">
                    {#if $heosPlaybackStatus.imageUrl}
                      <img src={$heosPlaybackStatus.imageUrl} alt="" class="h-full w-full object-cover" loading="lazy" />
                    {:else}
                      <div class="h-full w-full bg-white/10 flex items-center justify-center">
                        <svg viewBox="0 0 24 24" class="h-10 w-10 text-white/30" fill="currentColor"><path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/></svg>
                      </div>
                    {/if}
                    <div class="absolute inset-0 bg-gradient-to-t from-black/60 via-transparent to-transparent"></div>
                  </div>

                  <div class="min-w-0">
                    <div class="text-lg font-semibold text-white leading-tight truncate">{$heosPlaybackStatus.artist ?? $heosPlaybackStatus.source ?? 'Musik'}</div>
                    <div class="text-white/60 text-sm mt-1 leading-snug line-clamp-2">{$heosPlaybackStatus.title ?? $heosPlaybackStatus.album ?? 'Wiedergabe'}</div>
                  </div>
                </div>
              </div>
            {/if}

              {#if hueEnabled && hueLights.some(l => l.on)}
                <div class="mb-4 flex items-center gap-2 flex-wrap">
                  <svg viewBox="0 0 24 24" class={`h-4 w-4 shrink-0 ${tone === 'dark' ? 'text-amber-700/80' : 'text-amber-300/60'}`} fill="currentColor">
                    <path d="M9 21h6v-1H9v1zm3-19C8.69 2 6 4.69 6 8c0 2.39 1.42 4.44 3.46 5.39.33.15.54.49.54.86V16h4v-1.75c0-.37.21-.71.54-.86A5.99 5.99 0 0 0 18 8c0-3.31-2.69-6-6-6z"/>
                  </svg>
                  {#each hueLights.filter(l => l.on) as light (light.id)}
                    <div class="flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-white/8 border border-white/10">
                      <div
                        class="h-2 w-2 rounded-full shrink-0"
                        style="background-color: {light.colorHex || '#FBBF24'}; box-shadow: 0 0 6px {light.colorHex || '#FBBF24'}50;"
                      ></div>
                      <span class={`text-[11px] font-medium ${tone === 'dark' ? 'text-zinc-800/80' : 'text-white/60'}`}>{light.name}</span>
                    </div>
                  {/each}
                </div>
              {/if}
          </div>

          <div class="standby-clock" data-sidebar-clock>
            <Clock {tone} style={clockStyle} showDate />
          </div>

          <div class="standby-agenda hover-scroll">
            <div class="standby-events relative hover-scroll">
              {#if upcomingEvents.length === 0}
                <div class="text-white/60 text-lg">Keine kommenden Termine.</div>
              {:else}
                {@const page = standbyPages[standbyPageIndex] ?? []}
                {#key standbyPageIndex}
                  <div class="space-y-5 absolute inset-0" in:fade={{ duration: 400, delay: 200 }} out:fade={{ duration: 300 }}>
                    {#each page as e, idx (e.occurrenceId ?? `${e.id}:${e.startAt}`)}
                      {@const ps = e.persons && e.persons.length > 0 ? e.persons : e.person ? [e.person] : []}
                      {@const p0 = ps[0]}
                      {@const showMonthLabel = idx === 0 || monthKey(e.startAt) !== monthKey(page[idx - 1].startAt)}
                      <button
                        type="button"
                        class="w-full text-left py-4 border-b border-white/5 hover:bg-white/5 active:bg-white/8 transition -mx-4 px-4 rounded-xl"
                        on:click={() => openEditEventModal(e)}
                      >
                        <div class="flex items-start gap-4">
                          <div class="w-12 shrink-0 flex items-center justify-center pt-1">
                            {#if showMonthLabel}
                              <span class="text-[13px] font-black uppercase tracking-[0.2em] text-white/55">{monthAbbr(e.startAt)}</span>
                            {/if}
                          </div>
                          <div
                            class={`mt-1.5 h-3 w-3 rounded-full shrink-0 ${
                              e.tag
                                ? isHexColor(e.tag.color)
                                  ? 'bg-transparent'
                                  : dotBg[e.tag.color as TagColorKey] ?? 'bg-white/25'
                                : p0
                                  ? dotBg[p0.color as TagColorKey] ?? 'bg-white/25'
                                  : 'bg-white/25'
                            }`}
                            style={e.tag && isHexColor(e.tag.color) ? `background-color: ${e.tag.color}` : ''}
                          ></div>
                          <div class="min-w-0 flex-1">
                            <div class="text-2xl font-semibold truncate">{e.title}</div>
                            <div class="text-white/60 mt-1 text-lg">
                              {fmtUpcomingDate(e.startAt)}
                              {#if e.allDay}
                                <span> · Ganztägig</span>
                              {:else}
                                <span> · {fmtTimeRange(e.startAt, e.endAt)}</span>
                              {/if}
                              {#if e.location} <span> · {e.location}</span>{/if}
                              {#if ps.length > 0}
                                <span>
                                  · {#each ps as p, i (p.id)}{#if i > 0},{/if}<span class={`${textFg[p.color as TagColorKey] ?? 'text-white/80'} font-semibold ${i > 0 ? 'pl-0.5' : ''}`}>{p.name}</span>{/each}
                                </span>
                              {/if}
                            </div>
                            {#if e.description}
                              <div class="text-white/50 mt-2 text-base leading-tight">{e.description}</div>
                            {/if}
                          </div>
                        </div>
                      </button>
                    {/each}
                  </div>
                {/key}
              {/if}
            </div>

            {#if isDesktop() && musicWidgetEnabled}
              <DesktopMusicWidget onlyWhenPlaying />
            {:else if musicWidgetEnabled && $heosPlaybackStatus.isExternal}
              {#if standbyMode}
              <div class="standby-music mt-6 md:hidden">
                <div class="relative h-24 w-24 overflow-hidden rounded-none shadow-lg shadow-black/30">
                  {#if $heosPlaybackStatus.imageUrl}
                    <img src={$heosPlaybackStatus.imageUrl} alt="" class="h-full w-full object-cover" loading="lazy" />
                  {:else}
                    <div class="h-full w-full bg-white/10 flex items-center justify-center">
                      <svg viewBox="0 0 24 24" class="h-7 w-7 text-white/30" fill="currentColor"><path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/></svg>
                    </div>
                  {/if}
                  <div class="absolute inset-0 bg-gradient-to-t from-black/70 via-black/15 to-transparent"></div>
                  <div class="absolute inset-x-0 bottom-0 p-2">
                    <div class="text-sm font-semibold text-white leading-tight line-clamp-1">{$heosPlaybackStatus.artist ?? $heosPlaybackStatus.source ?? 'Musik'}</div>
                    <div class="text-[11px] text-white/70 leading-tight line-clamp-1">{$heosPlaybackStatus.title ?? $heosPlaybackStatus.album ?? 'Wiedergabe'}</div>
                  </div>
                </div>
              </div>
              {:else}
              <div class="standby-music mt-6 md:hidden">
                <div class="flex items-center gap-4">
                  <div class="h-14 w-14 overflow-hidden rounded-none shadow-lg shadow-black/30 shrink-0">
                    {#if $heosPlaybackStatus.imageUrl}
                      <img src={$heosPlaybackStatus.imageUrl} alt="" class="h-full w-full object-cover" loading="lazy" />
                    {:else}
                      <div class="h-full w-full bg-white/10 flex items-center justify-center">
                        <svg viewBox="0 0 24 24" class="h-5 w-5 text-white/30" fill="currentColor"><path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/></svg>
                      </div>
                    {/if}
                  </div>
                  <div class="min-w-0">
                    <div class="text-base font-semibold text-white truncate">{$heosPlaybackStatus.artist ?? $heosPlaybackStatus.source ?? 'Musik'}</div>
                    <div class="text-white/50 text-sm truncate">{$heosPlaybackStatus.title ?? $heosPlaybackStatus.album ?? 'Wiedergabe'}</div>
                  </div>
                </div>
              </div>
              {/if}
            {/if}

            {#if newsEnabled}
              <div class="mt-auto pt-6">
                {#if standbyNewsItems.length > 0}
                  <div class="standby-news-container relative h-[220px] w-full">
                    {#key standbyNewsIndex}
                      {@const n = standbyNewsItems[standbyNewsIndex]}
                      {@const validTeaser = n.teaser && n.teaser !== 'None' && n.teaser.trim() !== ''}
                      <div
                        class="standby-zeit-news absolute inset-0 w-full overflow-hidden rounded-2xl bg-white/5 backdrop-blur-md"
                        in:fade={{ duration: 600, delay: 300 }}
                        out:fade={{ duration: 300 }}
                      >
                        {#if n.imageUrl}
                          <div class="absolute inset-0 bg-cover bg-center opacity-45" style={`background-image: url('${n.imageUrl}');`}></div>
                          <div class="absolute inset-0 bg-gradient-to-r from-black/65 via-black/45 to-black/25"></div>
                        {:else}
                          <div class="absolute inset-0 bg-white/5"></div>
                        {/if}
                        <div class="relative px-6 pt-6 pb-9">
                          <div class="flex items-center gap-2 text-xs tracking-widest uppercase text-white/50 font-medium">
                            <span class="inline-block w-4 h-px bg-white/30"></span>
                            <span>News</span>
                            {#if standbyNewsMultiSource && n.source}
                              <span class="ml-2 text-white/35">{newsSourceLabel(n.source)}</span>
                            {/if}
                          </div>
                          <div class="mt-3 text-xl md:text-2xl font-semibold leading-snug text-shadow">{n.title}</div>
                          {#if validTeaser}
                            <div class="mt-3 text-white/60 text-base leading-relaxed line-clamp-3">{n.teaser}</div>
                          {/if}
                          {#if standbyNewsItems.length > 1}
                            <div class="mt-4 flex gap-1.5">
                              {#each standbyNewsItems as _, i}
                                <div class="h-1 rounded-full transition-all duration-300 {i === standbyNewsIndex ? 'w-6 bg-white/70' : 'w-1.5 bg-white/20'}"></div>
                              {/each}
                            </div>
                          {/if}
                        </div>
                      </div>
                    {/key}
                  </div>
                {:else}
                  <div class="standby-zeit-news w-full overflow-hidden rounded-2xl bg-white/5 backdrop-blur-md">
                    <div class="px-6 pt-6 pb-9">
                      <div class="flex items-center gap-2 text-xs tracking-widest uppercase text-white/50 font-medium">
                        <span class="inline-block w-4 h-px bg-white/30"></span>
                        <span>News</span>
                      </div>
                      <div class="mt-3 text-white/60 text-base">
                        {#if standbyNewsLoading}
                          Lade News…
                        {:else}
                          Keine Artikel verfügbar.
                        {/if}
                      </div>
                    </div>
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        </div>
    </div>
  </div>



  {/if}
  <HueControlModal
    open={hueModalOpen}
    {tone}
    loading={hueLoading}
    error={hueError}
    lights={hueLights}
    rooms={hueRooms}
    onClose={() => (hueModalOpen = false)}
    onRefresh={loadHueLights}
    onAllOff={turnAllLightsOff}
    onToggle={(id, on) => updateHueLight(id, { on })}
    onSetBrightness={(id, brightness) => updateHueLight(id, { brightness })}
    onSetColor={(id, hexColor) => updateHueLight(id, { hexColor })}
    onRoomToggle={(groupedLightId, on) => updateHueRoom(groupedLightId, { on })}
    onRoomSetBrightness={(groupedLightId, brightness) => updateHueRoom(groupedLightId, { brightness })}
  />

  <AddEventModal
    minimal
    open={showAddEventModal}
    {tone}
    {selectedDate}
    {eventToEdit}
    {editScope}
    occurrenceStartAt={editOccurrenceStartAt}
    {outlookConnected}
    {todoEnabled}
    onClose={closeAddEventModal}
    onCreated={() => loadEvents()}
  />

  {#if readOnlyEvent}<ReadOnlyEventSheet event={readOnlyEvent} onClose={() => readOnlyEvent = null} />{/if}
  <RecurringEditChoiceModal
    open={recurringEditChoiceOpen}
    {tone}
    title={recurringEditChoiceEvent?.title ?? ''}
    onChoose={chooseRecurringEdit}
    onClose={closeRecurringEditChoice}
  />

  <!-- Week Planner Overlay -->
  {#if plannerOpen}
    <WeekPlanner
      {selectedDate}
      {events}
      {holidays}
      {tone}
      {outlookConnected}
      {todoEnabled}
      {recurringSuggestionsEnabled}
      {recurringSuggestionsWeekly}
      {recurringSuggestionsBiweekly}
      {recurringSuggestionsMonthly}
      {recurringSuggestionsBirthdays}
      backgroundUrl={backgroundLivingFieldEnabled ? '' : displayedPhoto}
      onSelect={onSelect}
      onEditEvent={openEditEventModal}
      onBack={closePlanner}
      onEventsChanged={loadEvents}
    />
  {/if}


  {#if isDesktop() && voiceConfigured && voiceProfileId && !plannerOpen}
    <div class="voice-dock" class:standby-hidden={(standbyMode || upcomingMode) && !voiceActive}>
      <VoiceAssistant profileId={voiceProfileId} bind:active={voiceActive}
        selectedDay={toDateInputValue(selectedDate)} onActivity={scheduleStandby} />
    </div>
  {/if}
</div>

<style>
  .voice-dock { position:fixed;left:50%;bottom:max(12px,env(safe-area-inset-bottom));transform:translateX(-50%);z-index:40; }
  .voice-dock.standby-hidden { visibility:hidden; }
  .standby-layout {
    position: absolute;
    inset: 0;
    display: grid;
    grid-template: "widgets agenda" minmax(0, 1fr) "clock agenda" auto / minmax(0, 1fr) minmax(0, 54%);
    gap: 1rem clamp(1.25rem, 4vw, 5rem);
    height: 100%;
    padding: clamp(1rem, 3vw, 2rem);
    padding-bottom: max(clamp(1rem, 3vw, 2rem), env(safe-area-inset-bottom));
  }
  .standby-widgets { grid-area: widgets; container-type: inline-size; }
  .standby-note-stack { display: grid; margin: 1.25rem 0 1rem; }
  .standby-note-stack.paper { padding: .5rem 1rem .75rem .8rem; }
  .standby-note-stack figure { grid-area: 1 / 1; width: min(17rem, 100%); min-width: 0; align-self: start; }
  .standby-note-stack figcaption { margin-top: .375rem; font-size: .75rem; }
  .print-window { box-shadow: 0 0 0 1px rgb(63 53 37 / 13%); }
  .paper figure { display: grid; grid-template: auto 2.5rem / minmax(0, 1fr); transform: rotate(-2.5deg); padding: 10px 10px 0; }
  .paper figcaption {
    margin: 0; padding: 0 .4rem; line-height: 2.5rem;
    color: #484039; font-family: Georgia, serif; font-size: 1rem; font-style: italic;
  }
  .standby-agenda { grid-area: agenda; display: flex; flex-direction: column; }
  .standby-widgets, .standby-agenda { min-height: 0; min-width: 0; overflow: auto; overscroll-behavior: contain; }
  .standby-events { flex: 1 0 9rem; overflow: auto; }
  .standby-weather-tasks { display: grid; grid-template-columns: minmax(0, 16.5rem) minmax(0, 1fr); align-items: start; gap: clamp(.9rem, 2vw, 2rem); }
  @container (max-width: 29rem) {
    .standby-weather-tasks { grid-template-columns: minmax(0, 1fr); }
  }
  .standby-clock { grid-area: clock; align-self: end; }
  @media (min-width: 1024px) {
    .standby-layout { grid-template-columns: minmax(0, 42%) minmax(0, 44%); justify-content: space-between; }
  }
  @media (max-width: 767px) {
    .standby-layout {
      grid-template: "widgets" minmax(0, max-content) "agenda" minmax(0, 1fr) "clock" auto / minmax(0, 1fr);
      gap: .75rem;
    }
    .standby-widgets { max-height: 50dvh; }
  }

  .dashboard-tone-dark {
    color: rgb(24 24 27);
  }

  .field-shortcut { position:absolute; z-index:31; top:.5rem; left:.5rem; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }
  .field-shortcut:focus-visible { width:auto; height:auto; clip-path:none; padding:.45rem .8rem; border-radius:.6rem; background:#252729; color:white; }
  .living-field-active :global(.glass-dashboard-flat),
  .living-field-active :global(.glass-dashboard-blur) {
    background-color: rgb(248 248 246 / 18%);
  }

  .dashboard-tone-dark :global(.text-white) {
    color: rgb(24 24 27) !important;
  }

  .dashboard-tone-dark :global(.text-white\/80) {
    color: rgba(24, 24, 27, 0.82) !important;
  }

  .dashboard-tone-dark :global(.text-white\/70) {
    color: rgba(24, 24, 27, 0.74) !important;
  }

  .dashboard-tone-dark :global(.text-white\/60) {
    color: rgba(24, 24, 27, 0.66) !important;
  }

  .dashboard-tone-dark :global(.text-white\/50) {
    color: rgba(24, 24, 27, 0.56) !important;
  }

  .dashboard-tone-dark :global(.text-white\/40) {
    color: rgba(24, 24, 27, 0.46) !important;
  }

  .dashboard-tone-dark :global(.text-white\/35) {
    color: rgba(24, 24, 27, 0.4) !important;
  }

  .dashboard-tone-dark :global(.text-shadow) {
    text-shadow: 0 1px 8px rgba(255, 255, 255, 0.5), 0 0 2px rgba(255, 255, 255, 0.25) !important;
  }

  .standby-zeit-news {
    -webkit-mask-image: radial-gradient(120% 120% at 50% 50%, #000 72%, transparent 100%);
    mask-image: radial-gradient(120% 120% at 50% 50%, #000 72%, transparent 100%);
  }

  /* Standby news must always show white text regardless of dashboard tone */
  .dashboard-tone-dark :global(.standby-zeit-news) {
    color: rgb(255 255 255) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .text-white\/50) {
    color: rgba(255, 255, 255, 0.5) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .text-white\/60) {
    color: rgba(255, 255, 255, 0.6) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .text-white\/35) {
    color: rgba(255, 255, 255, 0.35) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .text-white\/70) {
    color: rgba(255, 255, 255, 0.7) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .bg-white\/30) {
    background-color: rgba(255, 255, 255, 0.3) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .bg-white\/70) {
    background-color: rgba(255, 255, 255, 0.7) !important;
  }
  .dashboard-tone-dark :global(.standby-zeit-news .bg-white\/20) {
    background-color: rgba(255, 255, 255, 0.2) !important;
  }
</style>
