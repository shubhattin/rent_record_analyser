import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = async ({ locals }) => {
  return {
    user_info: locals.user,
    user_access: locals.access
  };
};
