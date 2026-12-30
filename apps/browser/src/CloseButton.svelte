<script>
  import Icon from './Icon.svelte';

  let { onclick, disabled = false, label = 'Close' } = $props();
</script>

<button type="button" class="close-button" aria-label={label} title={label} {disabled} {onclick}>
  <Icon name="close" size={22} />
</button>
