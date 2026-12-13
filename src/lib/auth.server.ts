import { PUBLIC_BETTER_AUTH_URL } from '$env/static/public';
import { eq } from 'drizzle-orm';
import { db } from '~/db/db';
import { user_permissions } from '~/db/schema';
import type { authClient } from './auth-client';

export type AuthSession = typeof authClient.$Infer.Session;
export type UserAccess = 'admin' | 'adder' | 'viewer';

/** Resolve the session by forwarding the request's `Cookie` header to the auth server. */
export async function getSessionFromCookie(cookie: string | null): Promise<AuthSession | null> {
  if (!cookie) return null;
  try {
    const res = await fetch(`${PUBLIC_BETTER_AUTH_URL}/api/auth/get-session`, {
      headers: { Cookie: cookie }
    });
    if (!res.ok) return null;
    const session = (await res.json()) as AuthSession | null;
    return session?.user?.id ? session : null;
  } catch {
    return null;
  }
}

/** Auth-server admins can do everything; everyone else needs a `user_permissions` row. */
export async function getUserAccess(user: AuthSession['user'] | null | undefined) {
  if (!user) return null;
  if (user.role === 'admin') return 'admin' satisfies UserAccess;
  const permission = await db.query.user_permissions.findFirst({
    where: eq(user_permissions.user_id, user.id),
    columns: { role: true }
  });
  return (permission?.role ?? null) satisfies UserAccess | null;
}

export type UserName = { id: string; name: string };

/** Look up display names for user ids on the auth server (forwards the caller's cookie). */
export async function getUserNames(ids: string[], cookie: string | null) {
  const names = new Map<string, UserName>();
  const unique = [...new Set(ids)];
  if (!cookie || unique.length === 0) return names;
  try {
    const url = new URL('/api/users/names', PUBLIC_BETTER_AUTH_URL);
    url.searchParams.set('ids', unique.join(','));
    const res = await fetch(url, { headers: { Cookie: cookie } });
    if (res.ok) {
      const { users } = (await res.json()) as { users: UserName[] };
      for (const u of users) names.set(u.id, { id: u.id, name: u.name });
    }
  } catch {
    /* names are cosmetic; fall back to ids */
  }
  return names;
}
