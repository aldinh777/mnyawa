<script>
  import { onMount, tick } from 'svelte';
  import { requireStorage, vaultOperation } from './seed.js';
  import SeedGrid from './SeedGrid.svelte';
  import { recordId } from './store.js';

  let {
    source,
    action,
    menu,
    group,
    wallet,
    seed,
    networks,
    accounts,
    store,
    save,
    close,
    imported,
    preview,
    validate,
  } = $props();
  const labels = {
    create: 'Create a new wallet',
    import: 'Import recovery phrase',
    derive: 'Add account',
    reveal: 'Reveal recovery phrase',
    delete: 'Delete seed wallet',
  };
  const controller = new AbortController();
  const { signal } = controller;
  let busy = $state(false),
    message = $state(''),
    step = $state('entry'),
    name = $state('BIP39');
  let network = $state(''),
    contracts = $state.raw([]),
    contract = $state('');
  let password = $state(),
    repeat = $state(),
    phrase = $state(),
    title = $state();
  let pending, timer;
  const newWallet = $derived(action === 'create' || action === 'import');
  const first = $derived(!menu?.seeds.length);

  function wipe() {
    for (const field of [password, repeat]) if (field) field.value = '';
    phrase?.clear();
  }
  function cancel() {
    clearTimeout(timer);
    controller.abort();
    wipe();
    pending = null;
    close();
  }
  function activity() {
    clearTimeout(timer);
    timer = setTimeout(cancel, 120000);
  }
  onMount(() => {
    const taken = menu?.groups.find((g) => g.name === group)?.wallets ?? [];
    for (let i = 2; taken.includes(name); i++) name = 'BIP39 ' + i;
    title.focus();
    activity();
    return () => {
      clearTimeout(timer);
      controller.abort();
      wipe();
    };
  });
  async function show(bytes) {
    try {
      step = 'words';
      await tick();
      if (!signal.aborted) {
        phrase.load(bytes);
        title.focus();
      }
    } finally {
      bytes.fill(0);
    }
  }
  async function choose() {
    contract = '';
    contracts = [];
    if (!network) return;
    busy = true;
    message = '';
    try {
      contracts = await vaultOperation(source, 'contracts', signal, { options: { network } });
    } catch {
      message = 'Cannot load network options.';
      network = '';
    } finally {
      busy = false;
    }
  }
  async function submit(event) {
    event.preventDefault();
    if (busy || signal.aborted) return;
    message = '';
    busy = true;
    try {
      if (newWallet) validate(name.trim());
      const encoded = new TextEncoder().encode(password.value);
      const size = encoded.length;
      encoded.fill(0);
      if (size < 12 || size > 128 || !password.value.trim())
        throw new Error('Use a password of 12–128 bytes.');
      if (repeat && password.value !== repeat.value) throw new Error('Passwords do not match.');
      if (newWallet) await requireStorage();
      signal.throwIfAborted();
      const id = newWallet ? menu?.seeds[0]?.id : seed.id;
      const record = pending ?? (id ? await store.readVault(id) : undefined);
      signal.throwIfAborted();
      const options =
        action === 'derive'
          ? {
              network,
              contract,
              saved: accounts
                .filter((a) => a.network === network && a.group === group && a.wallet === wallet)
                .map((a) => a.address),
            }
          : {};
      const request = vaultOperation(source, pending ? 'confirm' : action, signal, {
        password: password.value,
        words: phrase?.read(),
        record,
        options,
      });
      wipe();
      const result = await request;
      signal.throwIfAborted();
      if (action === 'create' && !pending) {
        pending = result.record;
        await show(result.words);
      } else if (newWallet) {
        const add = pending ?? result.record;
        await save(
          accounts,
          { action: 'create', group, wallet: name.trim(), seedId: recordId(add) },
          { add },
        );
        if (signal.aborted) return;
        if (action === 'import') imported(result.candidates);
        else close();
      } else if (action === 'derive') {
        preview(network, result);
      } else if (action === 'reveal') {
        await show(result);
      } else if (action === 'delete') {
        await save(
          accounts,
          { action: 'delete', target: 'wallet', removeSeed: id },
          { remove: id },
        );
        close(true);
      }
    } catch (e) {
      wipe();
      if (!signal.aborted) message = e.message;
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window
  onpagehide={cancel}
  onkeydown={(e) => (e.key === 'Escape' ? cancel() : activity())}
  onpointerdown={activity}
/>
<h1 tabindex="-1" bind:this={title}>
  {step === 'words'
    ? 'Your recovery phrase'
    : step === 'confirm'
      ? 'Verify your backup'
      : labels[action]}
</h1>
<p class="notice">
  Experimental · Disposable test wallets only. Never use real funds or a real recovery phrase.
</p>
{#if step === 'words'}
  <p>
    Anyone with these words controls the wallet. Write them down in order and keep them offline.
  </p>
  <SeedGrid mode="display" bind:this={phrase} />
  {#if action === 'create'}
    <button
      class="primary"
      onclick={() => {
        wipe();
        step = 'confirm';
        tick().then(() => title?.focus());
      }}>I wrote down all 12 words</button
    >
  {:else}
    <button class="primary" onclick={cancel}>Hide and close</button>
  {/if}
{:else}
  <form onsubmit={submit} autocomplete="off" class="seed-form" oninput={activity}>
    {#if newWallet && step === 'entry'}
      <p>
        {action === 'create'
          ? 'Generate a 12-word English BIP39 phrase on this device.'
          : 'Enter 12, 15, 18, 21 or 24 English BIP39 words. Only an empty BIP39 passphrase is supported.'}
      </p>
      <label>Wallet name<input required maxlength="18" bind:value={name} disabled={busy} /></label>
      <small>Group · {group}</small>
    {:else}
      <p>{group} / {newWallet ? name : wallet}</p>
    {/if}
    {#if action === 'derive'}
      <label
        >Network<select required bind:value={network} onchange={choose} disabled={busy}>
          <option value="">Choose network</option>
          {#each networks as n}<option value={n.slug}>{n.name} · {n.symbol}</option>{/each}
        </select></label
      >
      {#if contracts.length}
        <label
          >Contract<select required bind:value={contract} disabled={busy}>
            <option value="">Choose contract</option>
            {#each contracts as c}<option value={c}>{c}</option>{/each}
          </select></label
        >
      {/if}
      <p>Derive the next receiving address offline. Review it before contacting providers.</p>
    {:else if action === 'delete'}
      <p>
        This removes the encrypted seed from this browser. Only your offline backup can restore it.
      </p>
      <label class="confirm"
        ><input type="checkbox" required /> I have a backup and want to delete this wallet.</label
      >
    {:else if action === 'reveal'}
      <p>
        Anyone who sees the words can control this wallet. Check your surroundings before
        continuing.
      </p>
    {/if}
    {#if action === 'import' || step === 'confirm'}
      <SeedGrid mode={step === 'confirm' ? 'confirm' : 'import'} {busy} bind:this={phrase} />
    {/if}
    <label class="password-field"
      >{first && step === 'entry' ? 'Set profile password' : 'Profile password'} · Required
      <input
        type="password"
        required
        bind:this={password}
        maxlength="128"
        autocomplete="off"
        disabled={busy}
      />
    </label>
    {#if first && step === 'entry'}
      <small
        >Use 12–128 bytes. Each English letter counts as one byte. One password protects all seed
        wallets in this browser profile.</small
      >
      <label
        >Confirm password<input
          type="password"
          required
          maxlength="128"
          bind:this={repeat}
          autocomplete="off"
          disabled={busy}
        /></label
      >
    {/if}
    {#if newWallet}
      <p>
        Clearing site data erases this local vault. Keep an offline backup. There is no password
        reset.
      </p>
    {/if}
    {#if message}<p role="alert" class="notice">{message}</p>{/if}
    <button
      class="primary"
      disabled={busy || (action === 'derive' && (!network || (contracts.length && !contract)))}
    >
      {busy
        ? 'Working…'
        : step === 'confirm'
          ? 'Verify and save'
          : action === 'create'
            ? 'Generate recovery phrase'
            : action === 'import'
              ? 'Encrypt and save'
              : action === 'derive'
                ? 'Preview address'
                : labels[action]}
    </button>
  </form>
{/if}
{#if step !== 'words' || action === 'create'}<button class="secondary" onclick={cancel}
    >Cancel</button
  >{/if}
