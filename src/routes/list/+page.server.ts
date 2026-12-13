import { redirect } from '@sveltejs/kit';
import { get_rent_data_page } from '~/api/routers/rent_data.js';

export const load = async ({ locals }) => {
  if (!locals.access) redirect(302, '/login');

  const data = await get_rent_data_page({
    limit: 20,
    cookie: locals.cookie
  });

  return {
    rent_data: data.data,
    lastId: data.lastID,
    lastDate: data.lastDate
  };
};
