<script>
  import Icon from './Icon.svelte';

  let { account, row, hidden = $bindable(), token = null, label = '', kind = '' } = $props();
  let result = $state('');
  let failed = $state(false);

  async function copy(value, name) {
    try {
      await navigator.clipboard.writeText(value);
      failed = false;
      result = name === 'address' ? 'Address copied' : name + ' copied';
    } catch {
      failed = true;
      result = 'Select and copy the ' + name + ' above.';
    }
  }
</script>

{#snippet address(title, value, name, icon)}
  <div class="asset-address">
    <div>
      <b><Icon name={icon} size={17} />{title}</b>
      <code dir="ltr">{value}</code>
    </div>
    <button class="icon" title={'Copy ' + name} aria-label={'Copy ' + name} onclick={() => copy(value, name)}>
      <Icon name="copy" size={18} />
    </button>
  </div>
{/snippet}

<div class="asset-account">
  {#if hidden}
    <button class="secondary" onclick={() => hidden = false}><Icon name="eye" /> Show balances and address</button>
  {:else}
    {@render address('Public address', account.address, 'address', 'wallet')}
  {/if}
  {#if token && !kind}
    {@render address(label, token.id, label, 'network')}
  {/if}
  <div aria-live="polite" class:failure={failed} class:success={!failed}>{result}</div>
  <div class="asset-tags">
    {#if row.derivationPath}
      <span><Icon name="key" size={15} /><span class="sr-only">Derivation path</span>{row.derivationPath}</span>
    {:else}
      <span><Icon name="eye" size={15} />Watch only</span>
    {/if}
    {#if row.contract}<span><Icon name="shield" size={15} />Wallet contract · {row.contract}</span>{/if}
    {#if kind}<span>{kind} · #{token.id.split(':')[1]}</span>
    {:else if token}<span>{token.decimals} decimals</span>{/if}
  </div>
</div>
