<script>
  let { name, id, store, size = 32, backdrop = false } = $props();
  let canvas = $state();
  let loaded = $state(false);
  const initials = $derived(name.split(/\s+/).slice(0, 2).map((word) => word[0]).join('').toUpperCase());
  const hue = $derived(Array.from(name).reduce((hash, c) => (hash * 31 + c.charCodeAt(0)) % 360, 0));

  $effect(() => {
    loaded = false;
    if (!id || !canvas) return;
    let cancelled = false;
    async function draw() {
      const blob = await store.readAvatar(id);
      if (cancelled || !(blob instanceof Blob) || blob.size > 512 * 1024 ||
          !['image/webp', 'image/png'].includes(blob.type)) return;
      const image = await createImageBitmap(blob);
      try {
        if (cancelled || image.width !== 256 || image.height !== 256) return;
        const context = canvas.getContext('2d');
        context.clearRect(0, 0, 256, 256);
        context.drawImage(image, 0, 0);
        loaded = true;
      } finally {
        image.close();
      }
    }
    // Missing or unreadable local images must never block wallet access.
    draw().catch(() => {});
    return () => { cancelled = true; };
  });
</script>

<span class={backdrop ? 'summary-art' : 'wallet-avatar'} aria-hidden="true"
  style:--size={size + 'px'} style:--hue={hue}>
  {#if !backdrop && !loaded}{initials}{/if}
  {#if id}<canvas bind:this={canvas} hidden={!loaded} width="256" height="256"></canvas>{/if}
</span>
