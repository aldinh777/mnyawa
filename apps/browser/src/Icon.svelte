<script>
  export let name;
  export let size = 20;
</script>

<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
  <use href={'#mnyala-' + name} />
</svg>
