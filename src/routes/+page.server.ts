import { redirect } from '@sveltejs/kit';
import { get_rent_data_analysis_page } from '~/api/routers/rent_data.js';

export const load = async ({ locals }) => {
  if (!locals.access) redirect(302, '/login');
  return await get_rent_data_analysis_page({ month_fetched: 0, next_month_limit: 4 });
};
