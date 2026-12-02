import { listOutlookConnections, type OutlookConnectionDto, type TodosResponseDto, type TodoItemDto } from '$lib/api';
import { isDesktop } from '$lib/desktop';

export const SUPER_PRODUCTIVITY_ID = -2;

export type TaskSource = OutlookConnectionDto & { preferred?: boolean };
type DesktopTodos = TodosResponseDto & {
  sources?: TaskSource[];
  providerWarning?: { message: string; lastUpdated: string | null };
};

export async function taskSources(meta: TodosResponseDto | null, includeOutlook = true): Promise<TaskSource[]> {
  if (isDesktop()) return (meta as DesktopTodos | null)?.sources ?? [];
  return includeOutlook ? listOutlookConnections().catch(() => []) : [];
}

export function taskProviderWarning(meta: TodosResponseDto): string {
  const warning = (meta as DesktopTodos).providerWarning;
  if (!warning) return '';
  const at = warning.lastUpdated && new Date(warning.lastUpdated).toLocaleString('de-DE');
  return at ? `${warning.message} Letzter Stand: ${at}.` : warning.message;
}

export function preferredTaskSource(sources: { id: number; preferred?: boolean }[], fallback = -1): number {
  const project = sources.find((c) => c.id === SUPER_PRODUCTIVITY_ID);
  return project ? (project.preferred === false ? -1 : project.id) : fallback;
}

export function plannerTaskDate(item: TodoItemDto): string | null {
  return item.connectionId === SUPER_PRODUCTIVITY_ID ? item.startAt ?? item.dueAt : item.dueAt;
}

export function draftNotice(result: { ok: true; notice?: string }): string | undefined {
  return result.notice;
}
