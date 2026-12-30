<script>
  import CoreLoading from './CoreLoading.svelte';
  import { onMount } from 'svelte';
  import App from './App.svelte';
  import WordmarkGradient from './WordmarkGradient.svelte';
  import { savedTheme } from './themes.js';

  let { start, loadVault } = $props();
  let preference;
  try {
    preference = localStorage.getItem('mnyawa-theme');
  } catch {}
  const theme = savedTheme(preference);
  let session = $state.raw(null);
  let saved = $state(false);
  let failed = $state(false);

  onMount(() => {
    start((empty) => {
      if (empty) session = {};
      else saved = true;
    }).then(
      (result) => (session = result),
      () => (failed = true),
    );
  });
</script>

{#if session && !failed}
  <App {...session} {loadVault} initialTheme={theme} />
{:else}
  <div class="startup" data-theme={theme.id} data-mode={theme.mode}>
    {#snippet wordmark()}
      <WordmarkGradient />
      <svg width="194" height="50" fill="var(--ink)" role="img" aria-label="Mnyala Wallet">
        <use href="#mnyala-full-name" />
      </svg>
    {/snippet}
    {#if failed}
      {@render wordmark()}
      <p role="alert">Unable to start Mnyala. Check the connection and WebAssembly support, then reload.</p>
    {:else if saved}
      <CoreLoading>{@render wordmark()}</CoreLoading>
    {/if}
  </div>
{/if}
