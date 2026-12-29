<script>
  import { onDestroy, tick } from 'svelte';
  import Icon from './Icon.svelte';

  let { mode, busy = false } = $props();
  const lengths = [12, 15, 18, 21, 24];
  let count = $state(12);
  let visible = $state(false);
  let error = $state('');
  let container;
  let backup;
  const reading = $derived(mode === 'display');
  const inputs = () => Array.from(container?.querySelectorAll('input') ?? []);

  export function clear() {
    visible = false;
    backup?.fill(0);
    backup = undefined;
    for (const field of inputs()) field.value = '';
    for (const cell of container?.querySelectorAll('strong') ?? []) cell.textContent = '••••';
  }
  onDestroy(clear);

  // Keep the phrase out of reactive state. Only decode it for an explicit reveal.
  export function load(bytes) {
    const size = 1 + bytes.reduce((n, b) => n + Number(b === 32), 0);
    if (!lengths.includes(size)) throw new Error('Invalid recovery phrase length.');
    count = size;
    backup = bytes.slice();
  }
  function toggle() {
    visible = !visible;
    if (!reading) return;
    const words = visible ? new TextDecoder().decode(backup).split(' ') : [];
    container.querySelectorAll('strong').forEach((cell, i) => {
      cell.textContent = words[i] ?? '••••';
    });
  }
  export function read() {
    return inputs()
      .map((field) => field.value.trim())
      .join(' ');
  }
  function move(event, index) {
    const forward = event.key === ' ' || event.key === 'Enter';
    const back = event.key === 'Backspace' && !event.currentTarget.value;
    if (event.isComposing || (!forward && !back)) return;
    event.preventDefault();
    if (forward && !event.currentTarget.value) return;
    const fields = inputs();
    const next = fields[index + (forward ? 1 : -1)];
    if (next) next.focus();
    else if (forward)
      event.currentTarget.form.querySelector('label > input[type=password]').focus();
  }
  async function paste(event, index) {
    event.preventDefault();
    const value = event.clipboardData?.getData('text/plain')?.trim();
    if (!value) return;
    const parts = value.split(/\s+/);
    const full = index === 0 && mode === 'import' && lengths.includes(parts.length);
    if (
      parts.some((part) => !/^[a-z]{1,8}$/.test(part)) ||
      (!full && index + parts.length > count)
    ) {
      error = 'Check the word count and use lowercase English words.';
      return;
    }
    error = '';
    if (full) count = parts.length;
    await tick();
    const fields = inputs();
    if (!fields.length || busy) return;
    parts.forEach((word, i) => (fields[index + i].value = word));
    fields[Math.min(index + parts.length, fields.length - 1)].focus();
  }
</script>

<fieldset class="seed-grid" class:importing={mode === 'import'} disabled={busy}>
  <legend>{mode === 'confirm' ? 'Re-enter all 12 words in order' : 'Recovery phrase'}</legend>
  <div class="grid-tools">
    {#if mode === 'import'}
      <select
        aria-label="Word count"
        bind:value={count}
        onchange={() => {
          error = '';
          visible = false;
        }}
      >
        {#each lengths as size}<option value={size}>{size} words</option>{/each}
      </select>
    {:else}
      <small>{count} words · English</small>
    {/if}
    <button type="button" class="link" aria-pressed={visible} onclick={toggle}>
      <Icon name={visible ? 'hidden' : 'eye'} size={17} />{visible ? 'Hide words' : 'Show words'}
    </button>
  </div>
  <div class="words" bind:this={container}>
    {#each Array(count) as _, i}
      <div class="word-cell">
        <span aria-hidden={!reading}>{i + 1}</span>
        {#if reading}
          <strong>••••</strong>
        {:else}
          <input
            type={visible ? 'text' : 'password'}
            aria-label={'Word ' + (i + 1)}
            required
            pattern={'[a-z]{1,8}'}
            autocomplete="off"
            autocorrect="off"
            autocapitalize="none"
            spellcheck="false"
            enterkeyhint="next"
            oninput={() => (error = '')}
            onkeydown={(event) => move(event, i)}
            onpaste={(event) => paste(event, i)}
          />
        {/if}
      </div>
    {/each}
  </div>
  {#if error}<small role="alert">{error}</small>{/if}
  {#if !reading}<small>Press Space to advance or paste the phrase into word 1.</small>{/if}
</fieldset>
