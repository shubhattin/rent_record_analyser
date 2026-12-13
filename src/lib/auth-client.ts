import { createAuthClient } from 'better-auth/svelte';
import { PUBLIC_BETTER_AUTH_URL } from '$env/static/public';
import { adminClient, usernameClient } from 'better-auth/client/plugins';

/** Talks directly to the shared auth server; its session cookie is shared across subdomains. */
export const authClient = createAuthClient({
  baseURL: PUBLIC_BETTER_AUTH_URL,
  plugins: [usernameClient(), adminClient()]
});

export const { useSession, signIn, signOut } = authClient;

export type UserInfo = (typeof authClient.$Infer.Session)['user'];
