import { isDesktop } from '$lib/desktop';
import { redirect } from '@sveltejs/kit';
import type { PageLoad } from './$types';

export const load: PageLoad = () => {
  if (isDesktop()) return {};
  throw redirect(302, '/login');
};
