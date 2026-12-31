<script>
  import { tick } from 'svelte';
  import Avatar from './Avatar.svelte';
  import Icon from './Icon.svelte';

  let { label, value, options, shortcut, busy, onselect, store } = $props();
  const id = $props.id();
  const current = $derived(options.findIndex((option) => option.name === value));
  const disabled = $derived(busy || !options.length);
  let root, trigger, list;
  let expanded = $state(false);
  let active = $state(0);
  let prefix = '', typedAt = 0;

  function close() {
    expanded = false;
    prefix = '';
  }
  function dismiss(event) {
    if (expanded && !root.contains(event.target)) close();
  }
  async function highlight(index) {
    active = index;
    await tick();
    if (expanded) list.children[index]?.scrollIntoView({ block: 'nearest' });
  }
  export function open() {
    if (disabled) return;
    trigger.focus();
    expanded = true;
    highlight(Math.max(0, current));
  }
  function choose(index) {
    close();
    trigger.focus();
    if (!disabled && index !== current) onselect(options[index].name);
  }
  function keydown(event) {
    if (disabled || event.ctrlKey || event.altKey || event.metaKey) return;
    const key = event.key;
    if (!expanded) {
      if (key === 'ArrowDown' || key === 'ArrowUp') {
        event.preventDefault();
        open();
      }
      return;
    }
    event.stopPropagation();
    if (key === 'Tab') {
      close();
      return;
    }
    event.preventDefault();
    if (key === 'Escape') close();
    else if (key === 'Enter' || key === ' ') choose(active);
    else if (key === 'Home') highlight(0);
    else if (key === 'End') highlight(options.length - 1);
    else if (key === 'ArrowDown') highlight(Math.min(active + 1, options.length - 1));
    else if (key === 'ArrowUp') highlight(Math.max(active - 1, 0));
    else if (key.length === 1) {
      prefix = (event.timeStamp - typedAt < 600 ? prefix : '') + key.toLowerCase();
      typedAt = event.timeStamp;
      const match = options.findIndex((option) => option.name.toLowerCase().startsWith(prefix));
      if (match >= 0) highlight(match);
    }
  }
</script>

<svelte:window onpointerdown={dismiss} onfocusin={dismiss} onblur={close} />

<div class="switcher" bind:this={root}>
  <button
    bind:this={trigger}
    class="switch-trigger"
    role="combobox"
    aria-label={label}
    aria-keyshortcuts={shortcut}
    aria-expanded={expanded}
    aria-controls={id}
    aria-activedescendant={expanded ? id + '-' + active : undefined}
    aria-disabled={disabled}
    disabled={!options.length}
    title={'Switch ' + label.toLowerCase() + (shortcut ? ' (' + shortcut + ')' : '')}
    onclick={() => expanded ? close() : open()}
    onkeydown={keydown}
  >
    {#if store && value}
      <Avatar name={value} id={options[current]?.avatar} {store} size={26} />
    {:else}
      <Icon name={options[current]?.icon ?? 'wallet'} size={17} />
    {/if}
    <span>{value || 'No wallets'}</span>
    <Icon name="down" size={14} />
  </button>
  <div bind:this={list} {id} class="switch-options" role="listbox" aria-label={label} hidden={!expanded}>
    {#if expanded}
      {#each options as option, i (option.name)}
        <div
          id={id + '-' + i}
          role="option"
          tabindex="-1"
          aria-selected={i === current}
          class:highlighted={active === i}
          onmousedown={(event) => event.preventDefault()}
          onclick={() => choose(i)}
          onkeydown={keydown}
        >
          {#if store}
            <Avatar name={option.name} id={option.avatar} {store} size={30} />
          {:else}
            <Icon name={option.icon} size={18} />
          {/if}
          <span class="switch-name">{option.name}<small>{#if store}<Icon name={option.icon} size={13} />{/if}{option.detail}</small></span>
          {#if i === current}<Icon name="check" size={18} />{/if}
        </div>
      {/each}
    {/if}
  </div>
</div>
