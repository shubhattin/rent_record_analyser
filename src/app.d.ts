// See https://kit.svelte.dev/docs/types#app
// for information about these interfaces
import type { AuthSession, UserAccess } from '$lib/auth.server';

declare global {
  namespace App {
    // interface Error {}
    interface Locals {
      user: AuthSession['user'] | null;
      access: UserAccess | null;
      cookie: string | null;
    }
    // interface PageData {}
    // interface PageState {}
    // interface Platform {}
  }
}

export {};
