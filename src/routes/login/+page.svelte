<script lang="ts">
  import AuthenticatePassword from '~/components/AuthenticatePassword.svelte';
  import UserControls from '~/components/UserControls.svelte';
  import { user_info } from '~/state/user.svelte';
</script>

<svelte:head>
  <title>Sign in | Rent Record</title>
</svelte:head>

<div class="mx-auto my-8 max-w-sm">
  {#if !$user_info}
    <AuthenticatePassword />
  {:else}
    <!-- Signed in, but no permission row and not an admin -->
    <div class="flex items-center justify-between">
      <div class="font-bold text-orange-600 dark:text-yellow-500">No access</div>
      <UserControls />
    </div>
    <p class="mt-2 text-sm">
      Signed in as <span class="font-semibold">{$user_info.name}</span>
      ({$user_info.email}), but this account has not been given access to the rent records. Ask an
      admin to grant access.
    </p>
  {/if}
</div>
