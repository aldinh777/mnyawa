<script>
  let { paused = $bindable(false) } = $props();
</script>

<svg class="contours" class:paused preserveAspectRatio="none" viewBox="0 0 650 840" aria-hidden="true">
  <g fill="none" stroke="var(--highlight)">
    {#each Array(32) as _, i}
      {@const rise = 260 - i * 6.5}
      <!-- Two identical 1000-unit waves meet with horizontal tangents. -->
      {@const wave = `c240 0 275 ${rise} 515 ${rise} s245 ${-rise} 485 ${-rise}`}
      <path d={`M${-8 * i} ${185 + i * 9} ${wave} ${wave}`} />
    {/each}
  </g>
</svg>

<svg
  viewBox="0 0 520 385"
  class="art"
  class:paused
  role="img"
  aria-label="A wallet with a metal clasp and the Mnyala flame"
>
  <defs>
    <linearGradient id="leather" x2=".8" y2=".85">
      <stop stop-color="var(--flame-mid)" />
      <stop offset=".45" stop-color="var(--flame-base)" />
      <stop offset="1" stop-color="var(--leather-shade)" />
    </linearGradient>
    <linearGradient id="edge" x2=".3" y2="1">
      <stop stop-color="var(--flame-tip)" />
      <stop offset=".5" stop-color="var(--flame-base)" />
      <stop offset="1" stop-color="var(--leather-edge)" />
    </linearGradient>
    <linearGradient id="metal" x2=".5" y2="1">
      <stop stop-color="var(--glint)" />
      <stop offset=".4" stop-color="var(--flame-tip)" />
      <stop offset="1" stop-color="var(--flame-base)" />
    </linearGradient>
    <linearGradient id="card" x2="1" y2="1">
      <stop stop-color="var(--card-sheen)" />
      <stop offset="1" stop-color="var(--card-ink)" />
    </linearGradient>
    <radialGradient id="shadow">
      <stop stop-opacity=".65" /><stop offset="1" stop-opacity="0" />
    </radialGradient>
    <filter id="grain">
      <feTurbulence type="fractalNoise" baseFrequency=".78" numOctaves="3" stitchTiles="stitch" />
    </filter>
    <clipPath id="front"><rect x="102" y="132" width="301" height="186" rx="31" /></clipPath>
    <clipPath id="clasp"><circle cx="345" cy="220" r="17" /></clipPath>
  </defs>
  <ellipse class="wallet-shadow" cx="263" cy="352" rx="184" ry="23" fill="url(#shadow)" />
  <!-- Keep the resting footprint interactive as the wallet shifts under the pointer. -->
  <path
    class="wallet-hit"
    transform="rotate(-11 258 190)"
    fill="transparent"
    d="M98 120Q98 84 134 84L346 28Q365 24 370 46L380 84Q408 87 408 120V293Q408 327 374 327H132Q98 327 98 293Z"
  />
  <g class="wallet-body" transform="rotate(-11 258 190)">
    <rect x="101" y="99" width="307" height="222" rx="34" fill="url(#edge)" />
    <rect x="106" y="104" width="295" height="186" rx="29" fill="var(--leather-edge)" />
    <g class="back-card" transform="rotate(-10 255 155)">
      <rect x="139" y="64" width="229" height="144" rx="17" fill="var(--leather-edge)" />
      <rect
        x="139"
        y="60"
        width="229"
        height="144"
        rx="17"
        fill="url(#metal)"
        stroke="var(--flame-tip)"
        stroke-width="2"
      />
      <path d="M160 82h36m-36 8h19" stroke="var(--leather-shade)" stroke-width="4" stroke-linecap="round" />
    </g>
    <g class="front-card" transform="rotate(6 255 155)">
      <rect x="148" y="88" width="234" height="140" rx="15" fill="var(--card-ink)" />
      <rect
        x="148"
        y="84"
        width="234"
        height="140"
        rx="15"
        fill="url(#card)"
        stroke="var(--card-rim)"
        stroke-width="1.6"
      />
      <rect x="167" y="101" width="30" height="21" rx="5" fill="url(#metal)" />
      <path d="M177 101v21m10-21v21m-20-10h10m10 0h10" stroke="var(--leather-shade)" />
      <circle cx="350" cy="111" r="11" fill="var(--flame-base)" /><circle
        cx="337"
        cy="111"
        r="11"
        fill="var(--flame-tip)"
        opacity=".8"
      />
    </g>
    <rect x="98" y="131" width="308" height="196" rx="35" fill="var(--leather-edge)" />
    <rect x="98" y="128" width="308" height="194" rx="35" fill="url(#edge)" />
    <rect
      x="102"
      y="132"
      width="301"
      height="186"
      rx="31"
      fill="url(#leather)"
      stroke="var(--flame-mid)"
      stroke-width="1.5"
    />
    <g clip-path="url(#front)" opacity=".16" style="mix-blend-mode:soft-light">
      <rect x="102" y="132" width="301" height="186" filter="url(#grain)" />
    </g>
    <rect
      x="113"
      y="143"
      width="279"
      height="164"
      rx="22"
      fill="none"
      stroke="var(--glint)"
      stroke-opacity=".66"
      stroke-dasharray="4 5"
      stroke-width="2"
      stroke-linecap="round"
    />
    <mask id="wallet-flame">
      <use href="#wallet-mark" x="146" y="192" width="64" height="64" />
    </mask>
    <rect x="146" y="192" width="64" height="64" fill="var(--bg)" mask="url(#wallet-flame)" />
    <rect x="306" y="196" width="112" height="77" rx="24" fill="var(--leather-edge)" opacity=".5" />
    <rect
      x="307"
      y="189"
      width="112"
      height="75"
      rx="23"
      fill="var(--card-ink)"
      stroke="var(--card-ink)"
      stroke-width="4"
    />
    <rect
      x="307"
      y="184"
      width="112"
      height="74"
      rx="23"
      fill="url(#card)"
      stroke="var(--card-rim)"
      stroke-width="2"
    />
    <circle cx="345" cy="223" r="20" fill="var(--card-ink)" /><circle
      cx="345"
      cy="220"
      r="17"
      fill="url(#metal)"
      stroke="var(--flame-tip)"
      stroke-width="2"
    />
    <circle cx="345" cy="220" r="9" fill="none" stroke="var(--leather-shade)" stroke-width="2" />
    <g clip-path="url(#clasp)" fill="white">
      <path class="clasp-glint" d="M316 239l20-38h9l-20 38zm13 0 20-38h3l-20 38z" opacity="0" />
    </g>
  </g>
  {#each [[63, 126, 13], [452, 54, 20], [464, 243, 10], [84, 304, 6]] as [x, y, s], i}
    <g transform={'translate(' + x + ' ' + y + ') scale(' + s + ')'}>
      <path
        class="sparkle"
        style:animation-delay={i * -1.3 + 's'}
        d="M0 -1.2Q0 0 1 0Q0 0 0 1.2Q0 0 -1 0Q0 0 0 -1.2"
        fill="var(--accent)"
      />
    </g>
  {/each}
</svg>
<button
  class="art-motion"
  aria-label={paused ? 'Resume wallet animation' : 'Pause wallet animation'}
  onclick={() => (paused = !paused)}
>
  <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
    <path d={paused ? 'M6 4L20 12 6 20Z' : 'M6 5h4v14H6zM14 5h4v14h-4z'} />
  </svg>
</button>
