<svg
  viewBox="0 0 520 385"
  class="art"
  role="img"
  aria-label="A tangerine wallet with a golden clasp and Mnyala flame"
>
  <defs>
    <linearGradient id="leather" x2=".8" y2=".85">
      <stop stop-color="var(--mnyala-mango)" /><stop offset=".45" stop-color="var(--mnyala-orange)" /><stop
        offset="1"
        stop-color="#b04000"
      />
    </linearGradient>
    <linearGradient id="edge" x2=".3" y2="1">
      <stop stop-color="var(--mnyala-banana)" /><stop offset=".5" stop-color="var(--mnyala-orange)" /><stop
        offset="1"
        stop-color="#803000"
      />
    </linearGradient>
    <linearGradient id="metal" x2=".5" y2="1">
      <stop stop-color="var(--mnyala-banana)" /><stop offset=".4" stop-color="var(--mnyala-mango)" /><stop
        offset="1"
        stop-color="var(--mnyala-orange)"
      />
    </linearGradient>
    <linearGradient id="card" x2="1" y2="1">
      <stop stop-color="#615451" /><stop offset="1" stop-color="var(--mnyala-dark-chocolate)" />
    </linearGradient>
    <radialGradient id="shadow">
      <stop stop-opacity=".65" /><stop offset="1" stop-opacity="0" />
    </radialGradient>
    <filter id="grain">
      <feTurbulence type="fractalNoise" baseFrequency=".78" numOctaves="3" stitchTiles="stitch" />
    </filter>
    <clipPath id="front"><rect x="102" y="132" width="301" height="186" rx="31" /></clipPath>
  </defs>
  <ellipse cx="263" cy="352" rx="184" ry="23" fill="url(#shadow)" />
  <g transform="rotate(-11 258 190)">
    <rect x="101" y="99" width="307" height="222" rx="34" fill="url(#edge)" />
    <rect x="106" y="104" width="295" height="186" rx="29" fill="#752700" />
    <g transform="rotate(-10 255 155)">
      <rect x="139" y="64" width="229" height="144" rx="17" fill="#ae6415" />
      <rect
        x="139"
        y="60"
        width="229"
        height="144"
        rx="17"
        fill="url(#metal)"
        stroke="var(--mnyala-banana)"
        stroke-width="2"
      />
      <path d="M160 82h36m-36 8h19" stroke="#c57a20" stroke-width="4" stroke-linecap="round" />
    </g>
    <g transform="rotate(6 255 155)">
      <rect x="148" y="88" width="234" height="140" rx="15" fill="#070608" />
      <rect
        x="148"
        y="84"
        width="234"
        height="140"
        rx="15"
        fill="url(#card)"
        stroke="#ac8d71"
        stroke-width="1.6"
      />
      <rect x="167" y="101" width="30" height="21" rx="5" fill="url(#metal)" />
      <path d="M177 101v21m10-21v21m-20-10h10m10 0h10" stroke="#a87538" />
      <circle cx="350" cy="111" r="11" fill="var(--mnyala-orange)" /><circle
        cx="337"
        cy="111"
        r="11"
        fill="var(--mnyala-banana)"
        opacity=".8"
      />
    </g>
    <rect x="98" y="131" width="308" height="196" rx="35" fill="#803000" />
    <rect x="98" y="128" width="308" height="194" rx="35" fill="url(#edge)" />
    <rect
      x="102"
      y="132"
      width="301"
      height="186"
      rx="31"
      fill="url(#leather)"
      stroke="var(--mnyala-mango)"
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
      stroke="var(--mnyala-banana)"
      stroke-opacity=".66"
      stroke-dasharray="4 5"
      stroke-width="2"
      stroke-linecap="round"
    />
    <image href="MARK_URI" x="146" y="192" width="64" height="64" opacity=".94" />
    <rect x="306" y="196" width="112" height="77" rx="24" fill="#752700" opacity=".5" />
    <rect
      x="307"
      y="189"
      width="112"
      height="75"
      rx="23"
      fill="#33282a"
      stroke="#1e1a1c"
      stroke-width="4"
    />
    <rect
      x="307"
      y="184"
      width="112"
      height="74"
      rx="23"
      fill="url(#card)"
      stroke="#725046"
      stroke-width="2"
    />
    <circle cx="345" cy="223" r="20" fill="var(--mnyala-dark-chocolate)" /><circle
      cx="345"
      cy="220"
      r="17"
      fill="url(#metal)"
      stroke="var(--mnyala-banana)"
      stroke-width="2"
    />
    <circle cx="345" cy="220" r="9" fill="none" stroke="#d77510" stroke-width="2" />
  </g>
  {#each [[63, 126, 13], [410, 54, 20], [464, 243, 10], [84, 304, 6]] as [x, y, s]}
    <path
      transform={'translate(' + x + ' ' + y + ') scale(' + s + ')'}
      d="M0 -1.2Q0 0 1 0Q0 0 0 1.2Q0 0 -1 0Q0 0 0 -1.2"
      fill="var(--mnyala-mango)"
    />
  {/each}
</svg>
