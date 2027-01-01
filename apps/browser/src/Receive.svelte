<script>
  import { onMount } from 'svelte';
  import CloseButton from './CloseButton.svelte';
  import Coin from './Coin.svelte';
  import Icon from './Icon.svelte';

  let { core, account, n, token, hidden, close } = $props();
  let dialog;
  let revealed = $state(false);
  let copied = $state(null);
  let downloadFailed = $state(false);
  const visible = $derived(!hidden || revealed);
  const qr = $derived.by(() => {
    if (!visible) return null;
    const { network, address, path } = account;
    try {
      return core('receiveQr', { network, address, path });
    } catch {
      return null;
    }
  });

  const radius = $derived((qr?.logo ?? 0) / 2);
  const markSize = $derived(radius * 1.28);
  const diskRadius = $derived(radius * 0.8);

  onMount(() => dialog.showModal());

  async function download() {
    if (!qr) return;
    downloadFailed = false;
    try {
      // Whole pixels per module preserve sharp edges and the four-module margin.
      const scale = 24;
      const canvas = document.createElement('canvas');
      canvas.width = canvas.height = (qr.width + 8) * scale;
      const ctx = canvas.getContext('2d');
      ctx.fillStyle = 'white';
      ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.scale(scale, scale);
      ctx.translate(4, 4);
      ctx.fillStyle = 'black';
      ctx.fill(new Path2D(qr.path));
      if (radius) {
        ctx.translate(qr.width / 2, qr.width / 2);
        for (const [r, color] of [[radius, 'white'], [diskRadius, 'black']]) {
          ctx.fillStyle = color;
          ctx.beginPath();
          ctx.arc(0, 0, r, 0, 2 * Math.PI);
          ctx.fill();
        }
        const mark = document.getElementById('wallet-mark');
        ctx.translate(-markSize / 2, -markSize / 2);
        ctx.scale(markSize / mark.viewBox.baseVal.width, markSize / mark.viewBox.baseVal.height);
        for (const path of mark.querySelectorAll('path')) {
          ctx.fillStyle = path.getAttribute('fill');
          ctx.fill(new Path2D(path.getAttribute('d')));
        }
      }
      const link = document.createElement('a');
      link.download = 'mnyala-' + n.slug + '-receive.png';
      const png = await new Promise((resolve) => canvas.toBlob(resolve, 'image/png'));
      if (!png) throw new Error();
      const url = URL.createObjectURL(png);
      link.href = url;
      setTimeout(() => URL.revokeObjectURL(url), 30000);
      link.click();
    } catch {
      downloadFailed = true;
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(account.address);
      copied = true;
    } catch {
      copied = false;
    }
  }
</script>

<dialog class="receive" bind:this={dialog} closedby="any" aria-labelledby="receive-title" onclose={close}>
  <div class="row heading">
    <div class="identity">
      <Coin {n} />
      <h2 id="receive-title">Receive {token?.symbol ?? n.symbol}</h2>
    </div>
    <CloseButton label="Close receive" onclick={() => dialog.close()} />
  </div>
  <div class="receive-network">{n.name} · {account.wallet}</div>
  {#if visible}
    {#if qr}
      <svg class="receive-qr" role="img" aria-label={n.name + ' address QR code'}
        viewBox={'-4 -4 ' + (qr.width + 8) + ' ' + (qr.width + 8)} shape-rendering="crispEdges">
        <rect x="-4" y="-4" width={qr.width + 8} height={qr.width + 8} fill="white" />
        <path fill="black" d={qr.path} />
        {#if qr.logo}
          <g transform={'translate(' + qr.width / 2 + ' ' + qr.width / 2 + ')'} shape-rendering="geometricPrecision">
            <circle r={radius} fill="white" />
            <circle r={diskRadius} fill="black" />
            <use href="#wallet-mark" x={-markSize / 2} y={-markSize / 2}
              width={markSize} height={markSize} />
          </g>
        {/if}
      </svg>
      <button class="qr-download" onclick={download}>
        <Icon name="import" size={18} /> Download PNG
      </button>
      {#if downloadFailed}<p class="failure" role="alert">Couldn’t create the PNG. You can still copy the address.</p>{/if}
    {:else}
      <p class="failure">QR code unavailable. Check the address before copying.</p>
    {/if}
    <code dir="ltr">{account.address}</code>
    <small>
      {#if n.slug === 'hypercore'}
        Hyperliquid account address. Check deposit instructions before use.
      {:else}
        Check the network and address. The QR code omits tags and memos.
      {/if}
      {#if !account.path}Watch only. Verify that you control this address.{/if}
    </small>
    <button class="primary" onclick={copy}><Icon name="copy" /> Copy address</button>
    <div aria-live="polite" class:success={copied === true} class:failure={copied === false}>
      {#if copied}Address copied{:else if copied === false}Select and copy the address above.{/if}
    </div>
  {:else}
    <button class="primary" onclick={() => revealed = true}>Show address and QR code</button>
  {/if}
  <button class="secondary" onclick={() => dialog.close()}>Back to details</button>
</dialog>
