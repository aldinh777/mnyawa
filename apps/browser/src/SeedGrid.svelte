<script>
  import { onDestroy, onMount, tick } from 'svelte';
  import { vaultOperation } from './seed.js';
  import { flare } from './flames.js';
  import Icon from './Icon.svelte';

  let { mode, source, busy = false } = $props();
  const lengths = [12, 15, 18, 21, 24];
  let count = $state(12);
  let visible = $state(false);
  let error = $state('');
  let container;
  let backup;
  const reading = $derived(mode === 'display');
  const inputs = () => Array.from(container?.querySelectorAll('input') ?? []);

  let dictionary;
  onMount(() => {
    if (reading) return;
    const controller = new AbortController();
    vaultOperation(source, 'dictionary', controller.signal)
      .then((list) => {
        if (controller.signal.aborted) return;
        dictionary = list;
        for (const field of inputs()) checkWord(field);
      })
      .catch(() => {
        if (!controller.signal.aborted) error = 'Word checks unavailable. The vault checks the full phrase on submit.';
      });
    return () => controller.abort();
  });

  function checkWord(field) {
    if (!field.value || !dictionary) {
      field.removeAttribute('aria-invalid');
      field.setCustomValidity('');
      return;
    }
    const valid = dictionary.has(field.value);
    field.setAttribute('aria-invalid', String(!valid));
    field.setCustomValidity(valid ? '' : 'Use an English BIP39 word.');
  }

  export function clear() {
    visible = false;
    backup?.fill(0);
    backup = undefined;
    for (const field of inputs()) {
      field.value = '';
      checkWord(field);
    }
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
      parts.some((part) => part.length > 32) ||
      (!full && index + parts.length > count)
    ) {
      error = 'Check the word count and length.';
      return;
    }
    error = '';
    if (full) count = parts.length;
    await tick();
    const fields = inputs();
    if (!fields.length || busy) return;
    parts.forEach((word, i) => {
      const field = fields[index + i];
      field.value = word;
      checkWord(field);
    });
    const next = fields[Math.min(index + parts.length, fields.length - 1)];
    next.focus();
    flare(next);
  }
</script>

<fieldset class="seed-grid" class:importing={mode === 'import'} disabled={busy}>
  <legend>{mode === 'confirm' ? 'Re-enter 12 words in order' : 'Recovery phrase'}</legend>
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
            oninput={(event) => {
              error = '';
              checkWord(event.currentTarget);
            }}
            onkeydown={(event) => move(event, i)}
            onpaste={(event) => paste(event, i)}
          />
        {/if}
      </div>
    {/each}
  </div>
  {#if error}<small class="failure" role="alert">{error}</small>{/if}
  {#if !reading}<small>Space advances. Paste a phrase in word 1.</small>{/if}
</fieldset>
