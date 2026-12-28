<script>
  export let name;
  export let size = 20;
  const paths = {
    arrow: 'M4 12h16m-7-7 7 7-7 7',
    back: 'M20 12H4m7 7-7-7 7-7',
    down: 'm6 9 6 6 6-6',
    close: 'M6 6l12 12M18 6 6 18',
    paste:
      'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3M9 3h6v4H9zM8 12h8m-8 4h5',
    hidden: 'M3 3l18 18M3 8q-1 2-1 4 9 12 16 6M7 6q8-4 15 6l-2 3M10 10a3 3 0 0 0 4 4',
    eye: 'M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0',
    shield: 'M12 2 3.5 5.5V11Q4 18 12 22Q20 18 20.5 11V5.5ZM8 12l3 3 5-6',
    search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
    plus: 'M12 5v14M5 12h14',
    help: 'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4 3q-1 .5-1 2m0 3h.01',
    refresh: 'M20 11a8 8 0 1 0-1 5m1-11v6h-6',
    moon: 'M21 13A9 9 0 0 1 11 3 9 9 0 1 0 21 13Z',
    sun: 'M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
    trash: 'M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7',
  };
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <path d={paths[name]} />
</svg>
