<script>
  import { onDestroy, tick } from 'svelte';
  import Avatar from './Avatar.svelte';
  import Icon from './Icon.svelte';

  let { menu, accounts, store, editAvatar, busy, vaultAvailable, editName, newWallet, selectWallet, startSeed, reorder } = $props();
  let collapsed = $state([]);
  let moving = $state(null);
  let list = $state();
  let drag = $state(null);
  let frame;
  // Keep the preview in place while IndexedDB commits, then use the saved menu.
  let pending = $state.raw(null);
  const preview = $derived(drag ?? (pending?.menu === menu ? pending : null));
  const groups = $derived.by(() => {
    if (!preview?.slot || preview.conflict) return menu.groups;
    const { row, slot } = preview;
    const result = menu.groups.map((g) => ({ ...g, wallets: [...g.wallets] }));
    if (row.kind === 'group') {
      result.splice(slot.index, 0, result.splice(row.index, 1)[0]);
    } else {
      result.find((g) => g.name === row.scope).wallets.splice(row.index, 1);
      result.find((g) => g.name === slot.group).wallets.splice(slot.index, 0, row.name);
    }
    return result;
  });
  let error = $state('');
  let announcement = $state('');

  function toggle(group) {
    moving = null;
    collapsed = collapsed.includes(group)
      ? collapsed.filter((name) => name !== group)
      : [...collapsed, group];
  }

  async function move(row, to, destination = row.scope) {
    const transfer = destination !== row.scope;
    if (busy || to < 0 || (!transfer && (to >= row.count || to === row.index))) return;
    error = '';
    let focus = row;
    try {
      await reorder(row.kind, row.subject, to, transfer ? destination : undefined);
      if (transfer) {
        collapsed = collapsed.filter((name) => name !== destination);
        moving = null;
        focus = { ...row, scope: destination };
      }
      announcement = row.name + ' moved to position ' + (to + 1) +
        (destination ? ' in ' + destination : '');
    } catch (e) {
      error = e.message;
    }
    await tick();
    const handles = list.querySelectorAll('.grip');
    [...handles].find((button) => button.dataset.scope === focus.scope &&
      button.dataset.name === focus.name)?.focus();
  }

  function showSteps(row) {
    moving = moving === row.id ? null : row.id;
  }

  function begin(event, row) {
    if (busy || drag || event.button !== 0 || !event.isPrimary) return;
    // Capture on the list because the handle changes parents during a transfer.
    list.setPointerCapture(event.pointerId);
    drag = {
      row, pointer: event.pointerId, x: event.clientX, y: event.clientY,
      started: false, slot: null, conflict: false,
    };
  }

  function locate() {
    const { x, y, row } = drag;
    const bounds = list.getBoundingClientRect();
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) {
      drag.slot = null;
      drag.conflict = false;
      return;
    }
    const cards = [...list.querySelectorAll('.wallet-group')];
    let scope = '';
    let rows = cards;
    if (row.kind === 'wallet') {
      const card = cards.find((el) => el.getBoundingClientRect().bottom >= y) ?? cards.at(-1);
      scope = card.dataset.group;
      const target = menu.groups.find((g) => g.name === scope);
      drag.conflict = scope !== row.scope && target.wallets.includes(row.name);
      if (collapsed.includes(scope) || drag.conflict) {
        drag.slot = { group: scope, index: target.wallets.length };
        return;
      }
      rows = [...card.querySelectorAll('.wallet-entry')];
    }
    // Ignore the placeholder so the insertion point stays stable under the pointer.
    let index = 0;
    for (const el of rows) {
      if (el.dataset.name === row.name) continue;
      const rect = el.getBoundingClientRect();
      if (y < rect.top + rect.height / 2) break;
      index++;
    }
    if (drag.slot?.index !== index || drag.slot?.group !== scope) drag.slot = { index, group: scope };
  }

  function autoScroll() {
    frame = undefined;
    if (!drag?.started) return;
    const edge = 48;
    const speed = Math.min(0, drag.y - edge) + Math.max(0, drag.y - innerHeight + edge);
    if (!speed) return;
    const before = scrollY;
    window.scrollBy(0, Math.sign(speed) * Math.ceil(Math.min(48, Math.abs(speed)) / 4));
    if (scrollY !== before) {
      locate();
      frame = requestAnimationFrame(autoScroll);
    }
  }

  function track(event) {
    if (drag?.pointer !== event.pointerId) return;
    const { clientX: x, clientY: y } = event;
    if (x === drag.x && y === drag.y) return;
    if (!drag.started && Math.hypot(x - drag.x, y - drag.y) < 5) return;
    if (!drag.started) {
      moving = null;
      error = '';
      drag.started = true;
    }
    drag.x = x;
    drag.y = y;
    locate();
    if (!frame) frame = requestAnimationFrame(autoScroll);
  }

  function cancel() {
    if (frame) cancelAnimationFrame(frame);
    frame = undefined;
    drag = null;
  }
  onDestroy(cancel);

  async function drop(event) {
    if (drag?.pointer !== event.pointerId) return;
    track(event);
    const { row, slot, started, conflict } = drag;
    cancel();
    if (!started) showSteps(row);
    else if (conflict) error = 'That group already has a wallet with this name. Rename one first.';
    else if (slot) {
      pending = { menu, row, slot };
      await move(row, slot.index, slot.group);
      pending = null;
    }
  }

  function escape(event) {
    if (event.key === 'Escape' && (drag || moving)) {
      event.preventDefault();
      cancel();
      moving = null;
    }
  }

  function keyMove(event, row) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    move(row, row.index + (event.key === 'ArrowDown' ? 1 : -1));
  }

  function entry(kind, subject, index, count) {
    return {
      kind, subject, index, count, name: subject[kind],
      scope: kind === 'group' ? '' : subject.group,
      id: JSON.stringify(subject),
    };
  }
</script>

<svelte:window onpointermove={track} onpointerup={drop} onpointercancel={cancel}
  onblur={cancel} onkeydowncapture={escape} />

{#snippet grip(row)}
  {@const label = 'Reorder ' + row.kind + ' ' + row.name}
  <button class="icon grip" title={label} aria-label={label} aria-expanded={moving === row.id}
    data-scope={row.scope} data-name={row.name}
    disabled={busy || (row.count < 2 && menu.groups.length < 2)} aria-keyshortcuts="ArrowUp ArrowDown"
    onpointerdown={(e) => begin(e, row)} onkeydown={(e) => keyMove(e, row)}
    onclick={(e) => {
      if (!e.detail) showSteps(row);
    }}>
    <svg width="16" height="20" viewBox="0 0 16 20" fill="currentColor" aria-hidden="true">
      {#each [4, 10, 16] as y}
        <circle cx="5" cy={y} r="1.6" /><circle cx="11" cy={y} r="1.6" />
      {/each}
    </svg>
  </button>
{/snippet}

{#snippet steps(row)}
  {#if moving === row.id}
    <div class="move-steps">
      {#if row.count > 1}
        <small>{row.index + 1} / {row.count}</small>
        {#each [-1, 1] as offset}
          <button disabled={busy || row.index + offset < 0 || row.index + offset >= row.count}
            onclick={() => move(row, row.index + offset)}>
            <Icon name="down" size={16} /> Move {offset < 0 ? 'up' : 'down'}
          </button>
        {/each}
      {/if}
      {#if row.kind === 'wallet' && menu.groups.length > 1}
        <select aria-label={'Move ' + row.name + ' to group'} disabled={busy}
          onchange={(event) => {
            const target = menu.groups.find((g) => g.name === event.currentTarget.value);
            event.currentTarget.value = '';
            if (target) move(row, target.wallets.length, target.name);
          }}>
          <option value="">Move to group…</option>
          {#each menu.groups.filter((g) => g.name !== row.scope) as g}
            <option value={g.name} disabled={g.wallets.includes(row.name)}>{g.name}</option>
          {/each}
        </select>
      {/if}
    </div>
  {/if}
{/snippet}

{#snippet actions(row, populated, seed)}
  {@const locked = seed && !vaultAvailable}
  {@const label = row.kind + ' ' + row.name}
  {@const reason = populated
    ? row.kind === 'group' ? 'Remove all wallets first' : 'Remove all accounts first'
    : locked ? 'Seed access unavailable' : 'Delete ' + label}
  {#if seed}
    <button class="icon" disabled={busy || locked} title={locked ? 'Seed access unavailable' : 'Reveal recovery phrase'}
      aria-label={'Reveal recovery phrase for ' + row.name}
      onclick={() => startSeed('reveal', row.subject)}><Icon name="key" size={18} /></button>
  {/if}
  <button class="icon" disabled={busy} title={'Rename ' + label} aria-label={'Rename ' + label}
    onclick={() => editName(row.kind, 'rename', row.subject)}><Icon name="edit" size={18} /></button>
  <button class="icon delete" disabled={busy || populated || locked} title={reason}
    aria-label={'Delete ' + label + (populated || locked ? ' · ' + reason : '')}
    onclick={() => seed ? startSeed('delete', row.subject) : editName(row.kind, 'delete', row.subject)}>
    <Icon name="trash" size={18} />
  </button>
{/snippet}

<div class="management-tools">
  <small>Drag or tap a handle to reorder or move wallets between groups.</small>
  <button class="new-group" disabled={busy} onclick={() => editName('group', 'group')}>
    <Icon name="plus" size={18} /> New group
  </button>
</div>
<span class="sr-only" role="status">{announcement}</span>
{#if error}<p class="failure" role="alert">{error}</p>{/if}
{#if drag?.started}
  <div class="drag-label" class:failure={drag.conflict} aria-hidden="true"
    style:--pointer-x={drag.x + 'px'} style:top={Math.max(92, drag.y) + 'px'}>
    {drag.row.name}
    {#if drag.conflict} · Name taken{:else if drag.slot?.group} · {drag.slot.group}{/if}
  </div>
{/if}
<div class="management-list" bind:this={list} class:dragging={drag?.started}>
  {#each groups as group, i (group.name)}
    {@const parent = entry('group', { group: group.name }, i, menu.groups.length)}
    {@const expanded = !collapsed.includes(group.name)}
    <div class="wallet-group" data-index={i} data-name={group.name} data-group={group.name}
      class:drop-target={drag?.row.kind === 'group' && drag.slot?.index === i}
      class:receiving={drag?.slot?.group === group.name}
      class:conflict={drag?.conflict && drag.slot?.group === group.name}>
      <div class="manager-row group-row">
        {@render grip(parent)}
        <button class="group-toggle" aria-expanded={expanded} onclick={() => toggle(group.name)}>
          <Icon name="down" size={18} />
          <b>{group.name}</b>
          <span class="wallet-count">{group.wallets.length}</span>
        </button>
        {@render actions(parent, group.wallets.length > 0, false)}
      </div>
      {@render steps(parent)}
      {#if expanded}
        <div class="wallet-children">
          {#each group.wallets as wallet, j (wallet)}
            {@const row = entry('wallet', { group: group.name, wallet }, j, group.wallets.length)}
            {@const placed = !preview?.conflict && preview?.slot?.group === group.name && preview.slot.index === j}
            {@const source = placed ? preview.row.scope : group.name}
            {@const matches = (item) => item.group === source && item.wallet === wallet}
            {@const seed = menu.seeds.some(matches)}
            {@const active = matches(menu)}
            <div class="wallet-entry" data-index={j} data-name={wallet} class:drop-target={placed}>
              <div class="manager-row" class:active-wallet={active}>
                {@render grip(row)}
                <button class="avatar-edit" title="Edit wallet avatar" aria-label={'Edit avatar for ' + wallet}
                  disabled={busy} onclick={() => { moving = null; editAvatar(row.subject); }}>
                  <Avatar name={wallet} id={menu.avatars?.find(matches)?.id} {store} />
                  <Icon name="edit" size={13} />
                </button>
                <button class="wallet-name" disabled={busy}
                  aria-label={'Open ' + wallet + ' in ' + group.name} aria-current={active ? 'true' : undefined}
                  onclick={() => !preview && selectWallet(group.name, wallet)}>
                  <b>{wallet}</b>
                  <small>{seed ? 'Seed phrase' : 'Watch only'}{#if active} · <strong>Active</strong>{/if}</small>
                </button>
                {@render actions(row, accounts.some(matches), seed)}
              </div>
              {@render steps(row)}
            </div>
          {/each}
          <button class="add-wallet" disabled={busy} onclick={() => newWallet(group.name)}>
            <Icon name="plus" size={17} /> New wallet
          </button>
        </div>
      {/if}
    </div>
  {/each}
</div>
<small class="management-hint">Only empty wallets and groups can be deleted.</small>
