import type { RequestEvent } from '@sveltejs/kit';

export async function createContext(event: RequestEvent) {
  const { user, access, cookie } = event.locals;
  return { user, access, cookie };
}

export type Context = Awaited<ReturnType<typeof createContext>>;
