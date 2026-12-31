<script>
  import { onMount, onDestroy } from 'svelte';
  import Avatar from './Avatar.svelte';
  import CloseButton from './CloseButton.svelte';

  let { target, store, save, close } = $props();
  let dialog, input, canvas = $state();
  let image = $state.raw(null);
  let zoom = $state(1);
  let x = $state(0), y = $state(0);
  let loading = $state(false), saving = $state(false);
  let error = $state('');
  let drag, disposed = false;
  const size = 256;
  const scale = $derived(image ? size * zoom / Math.min(image.width, image.height) : 1);

  onMount(() => dialog.showModal());
  onDestroy(() => {
    disposed = true;
    image?.close();
  });

  async function load() {
    const file = input.files[0];
    if (!file) return;
    input.value = '';
    error = '';
    if (!['image/jpeg', 'image/png', 'image/webp'].includes(file.type) || file.size > 10 * 1024 * 1024) {
      error = 'Choose a JPEG, PNG or WebP up to 10 MB.';
      return;
    }
    loading = true;
    try {
      const signature = new Uint8Array(await file.slice(0, 12).arrayBuffer());
      const header = String.fromCharCode(...signature);
      if (!(header.startsWith('\xff\xd8\xff') || header.startsWith('\x89PNG\r\n\x1a\n') ||
            (header.startsWith('RIFF') && header.endsWith('WEBP')))) {
        error = 'Choose a valid JPEG, PNG or WebP image.';
        return;
      }
      const bitmap = await createImageBitmap(file);
      if (disposed || bitmap.width * bitmap.height > 32000000) {
        bitmap.close();
        if (!disposed) error = 'Choose an image up to 32 megapixels.';
        return;
      }
      image?.close();
      image = bitmap;
      zoom = 1;
      x = y = 0;
    } catch {
      error = 'Could not open this image. Try a different file.';
    } finally {
      loading = false;
    }
  }

  function clamp(value, length, factor) {
    const limit = Math.max(0, (length * factor - size) / 2);
    return Math.min(limit, Math.max(-limit, value));
  }
  function pan(dx, dy) {
    x = clamp(x + dx, image.width, scale);
    y = clamp(y + dy, image.height, scale);
  }
  function resize(event) {
    const next = Number(event.currentTarget.value);
    const ratio = next / zoom;
    x = clamp(x * ratio, image.width, scale * ratio);
    y = clamp(y * ratio, image.height, scale * ratio);
    zoom = next;
  }
  function start(event) {
    if (event.button !== 0 || !event.isPrimary || saving || loading) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    drag = event;
  }
  function move(event) {
    if (drag?.pointerId !== event.pointerId) return;
    const factor = size / canvas.getBoundingClientRect().width;
    pan((event.clientX - drag.clientX) * factor, (event.clientY - drag.clientY) * factor);
    drag = event;
  }
  function nudge(event) {
    const step = event.shiftKey ? 10 : 1;
    if (event.key === 'ArrowLeft') pan(-step, 0);
    else if (event.key === 'ArrowRight') pan(step, 0);
    else if (event.key === 'ArrowUp') pan(0, -step);
    else if (event.key === 'ArrowDown') pan(0, step);
    else return;
    event.preventDefault();
  }
  $effect(() => {
    if (!image || !canvas) return;
    const ctx = canvas.getContext('2d');
    ctx.clearRect(0, 0, size, size);
    ctx.imageSmoothingQuality = 'high';
    const width = image.width * scale, height = image.height * scale;
    ctx.drawImage(image, (size - width) / 2 + x, (size - height) / 2 + y, width, height);
  });

  async function commit(remove) {
    if (saving || loading) return;
    saving = true;
    error = '';
    try {
      let blob = null;
      if (!remove) {
        blob = await new Promise((resolve) => canvas.toBlob(resolve, 'image/webp', 0.9));
        if (!blob) throw new Error('Could not prepare this image.');
      }
      await save(target, blob);
      dialog.close();
    } catch (e) {
      error = e.message || 'Could not save the avatar.';
    } finally {
      saving = false;
    }
  }
</script>

<dialog class="avatar-editor" bind:this={dialog} aria-labelledby="avatar-title" onclose={close}
  oncancel={(event) => { if (saving) event.preventDefault(); }}>
  <div class="row heading">
    <h2 id="avatar-title">Wallet avatar</h2>
    <CloseButton disabled={saving} onclick={() => dialog.close()} />
  </div>
  <small>{target.group} / {target.wallet}</small>
  {#if image}
    <button class="crop" aria-label="Move image with arrow keys or drag" disabled={saving}
      onpointerdown={start} onpointermove={move} onlostpointercapture={() => drag = null}
      onkeydown={nudge}>
      <canvas bind:this={canvas} width={size} height={size}></canvas>
    </button>
    <small>Drag or use arrow keys to position the image.</small>
    <label>Zoom
      <input type="range" min="1" max="4" step="0.01" value={zoom} oninput={resize} disabled={saving} />
      <output>{Math.round(zoom * 100)}%</output>
    </label>
  {:else}
    <div class="preview"><Avatar name={target.wallet} id={target.id} {store} size={104} /></div>
  {/if}
  <input hidden type="file" accept="image/jpeg,image/png,image/webp" bind:this={input} onchange={load} />
  <button class="secondary" disabled={loading || saving} onclick={() => input.click()}>
    {loading ? 'Loading…' : image || target.id ? 'Choose another image' : 'Choose image'}
  </button>
  <small>JPEG, PNG or WebP · Up to 10 MB · Saved only in this browser</small>
  {#if error}<p class="failure" role="alert">{error}</p>{/if}
  {#if image}
    <button class="primary" disabled={loading || saving} onclick={() => commit(false)}>Save avatar</button>
  {:else if target.id}
    <button class="remove" disabled={loading || saving} onclick={() => commit(true)}>Remove avatar</button>
  {/if}
</dialog>
