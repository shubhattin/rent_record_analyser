<script lang="ts">
  import Spinner from './Spinner.svelte';
  import { cl_join } from '~/tools/cl_join';
  import { authClient } from '$lib/auth-client';
  import { createMutation } from '@tanstack/svelte-query';
  import { goto } from '$app/navigation';

  let {
    pass_input_element = $bindable()
  }: {
    pass_input_element?: HTMLInputElement;
  } = $props();

  let user_id = $state('');
  let password = $state('');
  let error_message = $state<string | null>(null);

  const after_sign_in = () => goto('/', { invalidateAll: true });

  const pass_verify = createMutation({
    mutationFn: async () => {
      return await authClient.signIn.username({
        username: user_id,
        password
      });
    },
    async onSuccess(data) {
      if (data.error) {
        if (data.error.code === 'INVALID_USERNAME_OR_PASSWORD') {
          wrong_pass_status = true;
          password = '';
          pass_input_element && pass_input_element.focus();
        } else error_message = data.error.message ?? 'Sign in failed';
        return;
      }
      await after_sign_in();
    }
  });

  const google_sign_in = createMutation({
    mutationFn: async () => {
      const origin = window.location.origin;
      const { error } = await authClient.signIn.social({
        provider: 'google',
        callbackURL: `${origin}/`,
        errorCallbackURL: `${origin}/login`
      });
      if (error) throw error;
    },
    onError(err) {
      error_message = err.message ?? 'Google sign in failed';
    }
  });

  let wrong_pass_status = $state(false);
  $effect(() => {
    wrong_pass_status && setTimeout(() => (wrong_pass_status = false), 1000);
  });

  const check_pass_func = async (e: Event) => {
    e.preventDefault();
    error_message = null;
    if (password === '') return;
    $pass_verify.mutate();
  };
</script>

<div class="font-bold text-orange-600 dark:text-yellow-500">Authentication</div>
<form onsubmit={check_pass_func} class="mt-2 space-y-2.5">
  <input type="text" name="userid" class="input" placeholder="User ID" bind:value={user_id} />
  <input
    class={cl_join('input', wrong_pass_status && 'preset-tonal-error')}
    type="password"
    bind:value={password}
    placeholder="Password"
    required
    bind:this={pass_input_element}
  />
  <button
    type="submit"
    class="btn preset-filled-primary-400-600 gap-0 rounded-lg py-1 pr-4 pl-0 font-semibold"
  >
    <Spinner show={$pass_verify.isPending} />
    Submit
  </button>
</form>
<div class="my-3 text-sm text-gray-500 select-none dark:text-gray-400">or</div>
<button
  type="button"
  class="btn preset-outlined-surface-400-600 gap-2 rounded-lg px-4 py-1.5 font-semibold"
  disabled={$google_sign_in.isPending}
  onclick={() => {
    error_message = null;
    $google_sign_in.mutate();
  }}
>
  <svg class="size-5" viewBox="0 0 48 48" aria-hidden="true">
    <path
      fill="#EA4335"
      d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
    />
    <path
      fill="#4285F4"
      d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
    />
    <path
      fill="#FBBC05"
      d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
    />
    <path
      fill="#34A853"
      d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
    />
  </svg>
  Continue with Google
</button>
{#if error_message}
  <div class="mt-2 text-sm text-red-600 dark:text-red-400">{error_message}</div>
{/if}
