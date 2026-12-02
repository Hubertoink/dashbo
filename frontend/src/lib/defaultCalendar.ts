import { desktopRequest, isDesktop } from './desktop';

export async function defaultFamilyCalendar(): Promise<number | null> {
  if (!isDesktop()) return null;
  const link = await desktopRequest<{linked: boolean; calendarId?: number}>('/outlook/dashbohub');
  if (link?.linked === false) return null;
  if (link?.linked && Number.isSafeInteger(link.calendarId) && link.calendarId! > 0) return link.calendarId!;
  throw new Error('Der verknüpfte Webkalender konnte nicht ermittelt werden.');
}
