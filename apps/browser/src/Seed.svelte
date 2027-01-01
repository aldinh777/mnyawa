<script>
  import { onMount, tick } from 'svelte';
  import { backupPositions, vaultOperation } from './seed.js';
  import CloseButton from './CloseButton.svelte';
  import NetworkPicker from './NetworkPicker.svelte';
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
    cancelSeed,
    imported,
    preview,
    openMonero,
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
  let positions = $state.raw([]);
  let pending, timer;
  // Only the three requested words survive the transition to verification.
  let answers = [];
  function matchesWord(index, value) {
    const word = answers[index];
    return word?.length === value.length && word.every((byte, i) => byte === value.charCodeAt(i));
  }
  function clearAnswers() {
    for (const word of answers) word.fill(0);
    answers = [];
  }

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
    clearAnswers();
    pending = null;
    cancelSeed();
  }
  function handleKey(event) {
    if (event.key === 'Escape' && !event.defaultPrevented && !document.querySelector('dialog[open]')) {
      cancel();
    } else {
      activity();
    }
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
      clearAnswers();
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
  async function choose(n) {
    if (n.slug === 'xmr') {
      wipe();
      return openMonero();
    }
    network = n.slug;
    contract = '';
    contracts = [];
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
  const needsNetwork = $derived(action === 'derive' && (!network || (contracts.length > 0 && !contract)));

  async function submit(event) {
    event.preventDefault();
    if (busy || signal.aborted || needsNetwork) return;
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
        options: pending ? positions : options,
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
          { action: 'delete', target: 'wallet', subject: { group, wallet }, removeSeed: id },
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
  onkeydown={handleKey}
  onpointerdown={activity}
/>
<div class="row heading">
  <h1 tabindex="-1" bind:this={title}>
    {step === 'words'
      ? 'Your recovery phrase'
      : step === 'confirm'
        ? 'Verify your backup'
        : labels[action]}
  </h1>
  {#if step !== 'words' || action === 'create'}
    <CloseButton onclick={cancel} />
  {/if}
</div>
<p class="notice">
  Test only. Never use real funds or recovery words.
  {#if globalThis.location?.protocol === 'http:'}
    On HTTP, attackers can alter this page and steal your words.
  {/if}
</p>
{#if step === 'words'}
  <p>
    These words control your wallet. Save them offline in order.
  </p>
  <SeedGrid mode="display" bind:this={phrase} />
  {#if action === 'create'}
    <button
      class="primary"
      onclick={() => {
        positions = backupPositions();
        answers = phrase.selectWords(positions);
        wipe();
        step = 'confirm';
        tick().then(() => title?.focus());
      }}>I saved all 12 words</button
    >
  {:else}
    <button class="primary" onclick={cancel}>Hide and close</button>
  {/if}
{:else}
  <form onsubmit={submit} autocomplete="off" class="seed-form" oninput={activity}>
    {#if newWallet && step === 'entry'}
      <p>
        {action === 'create'
          ? '12 English BIP39 words, generated locally.'
          : 'English BIP39 words only. Passphrases aren’t supported.'}
      </p>
      <label>Wallet name<input required maxlength="18" bind:value={name} disabled={busy} /></label>
      <small>Group · {group}</small>
    {:else}
      <p>{group} / {newWallet ? name : wallet}</p>
    {/if}
    {#if action === 'derive'}
      <NetworkPicker
        {networks}
        selected={networks.find((n) => n.slug === network)}
        disabled={busy}
        onchoose={choose}
      />
      {#if contracts.length}
        <label
          >Contract<select required bind:value={contract} disabled={busy}>
            <option value="">Choose contract</option>
            {#each contracts as c}<option value={c}>{c}</option>{/each}
          </select></label
        >
      {/if}
      <p>Preview offline before contacting providers.</p>
    {:else if action === 'delete'}
      <p>
        This deletes the local seed. Only your offline backup can restore it.
      </p>
      <label class="confirm"
        ><input type="checkbox" required /> I have a backup. Delete this wallet.</label
      >
    {:else if action === 'reveal'}
      <p>
        Reveal in private. These words control your wallet.
      </p>
    {/if}
    {#if action === 'import' || step === 'confirm'}
      <SeedGrid {source} {positions} {matchesWord} mode={step === 'confirm' ? 'confirm' : 'import'} {busy} bind:this={phrase} />
    {/if}
    <label class="password-field"
      >{first && step === 'entry' ? 'Set profile password' : 'Profile password'}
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
        >12–128 bytes · One password for all seed wallets in this profile.</small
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
        Browsers can erase vaults. Back up offline. No password reset.
      </p>
    {/if}
    {#if message}<p class="notice failure" role="alert">{message}</p>{/if}
    <button
      class="primary"
      disabled={busy || needsNetwork}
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
