<script>
  let { n, size = 32 } = $props();
</script>

<svg class="coin" width={size} height={size} aria-hidden="true">
  <use href={'#network-' + n.slug} />
</svg>
