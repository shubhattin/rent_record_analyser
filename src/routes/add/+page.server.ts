import { redirect } from '@sveltejs/kit';

export const load = async ({ locals }) => {
  if (!locals.access) redirect(302, '/login');
  if (locals.access === 'viewer') redirect(302, '/');
};
