import { writable } from 'svelte/store';
import type { UserInfo } from '$lib/auth-client';

/** Synced from the layout's server data (session is resolved server-side via the auth server). */
export const user_info = writable<UserInfo | null | undefined>(null);
export const user_access = writable<'admin' | 'adder' | 'viewer' | null | undefined>(null);
