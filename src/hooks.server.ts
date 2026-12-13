import type { Handle } from '@sveltejs/kit';
import { createTRPCHandle } from 'trpc-sveltekit';
import { router } from '~/api/trpc_router';
import { createContext } from '~/api/context';
import { getSessionFromCookie, getUserAccess } from '$lib/auth.server';

export const handle_trpc: Handle = createTRPCHandle({ router, createContext });

export const handle: Handle = async ({ event, resolve }) => {
  const cookie = event.request.headers.get('cookie');
  const session = await getSessionFromCookie(cookie);
  event.locals.cookie = cookie;
  event.locals.user = session?.user ?? null;
  event.locals.access = await getUserAccess(session?.user);

  if (event.url.pathname.startsWith('/trpc')) {
    return handle_trpc({ event, resolve });
  }
  return resolve(event);
};
