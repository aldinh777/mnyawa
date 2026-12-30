<script>
  import { onMount } from 'svelte';

  let { children } = $props();
  let visible = $state(false);
  onMount(() => {
    const timer = setTimeout(() => (visible = true), 500);
    return () => clearTimeout(timer);
  });
</script>

<div class="core-loading" role="status" class:visible>
  {@render children?.()}
  <svg width="72" height="72" viewBox="0 0 80 80" aria-hidden="true">
    <defs>
      <linearGradient id="gear-fire" x2="0" y2="1">
        <stop stop-color="var(--flame-tip)" />
        <stop offset=".48" stop-color="var(--flame-mid)" />
        <stop offset="1" stop-color="var(--flame-base)" />
      </linearGradient>
    </defs>
    <g class="gear-wheel" fill="var(--flame-base)">
      {#each Array(10) as _, i}
        <path transform="rotate({i * 36} 40 40)" d="M33 12L35 5Q35 3 37 3H43Q45 3 45 5L47 12Z" />
      {/each}
      <circle cx="40" cy="40" r="26" fill="none" stroke="var(--flame-base)" stroke-width="8" />
    </g>
    <path class="gear-flame" fill="url(#gear-fire)"
      d="M39 22C43 33 27 35 27 45C27 52 33 57 40 57C48 57 54 51 54 43Q54 37 50 32Q50 38 46 40Q50 30 39 22Z" />
    <path fill="var(--flame-tip)" d="M40 39C41 45 34 46 34 51A6 6 0 0 0 46 51Q46 45 40 39Z" />
  </svg>
  Loading wallet tools…
</div>
