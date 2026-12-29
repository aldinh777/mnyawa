<script>
  import { onMount } from 'svelte';

  let trail;
  const capacity = 48;

  onMount(() => {
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    let last;
    const animations = [];
    const bursts = new Set();
    const blaze = document.createElement('i');
    blaze.className = 'button-blaze';
    blaze.setAttribute('aria-hidden', 'true');
    let index = 0;

    function reset() {
      last = undefined;
      for (const animation of animations) animation.cancel();
      animations.length = 0;
      index = 0;
      for (const burst of bursts) burst.remove();
      bursts.clear();
      blaze.remove();
    }

    function hover(event) {
      if (reduced.matches || event.pointerType !== 'mouse') return;
      const button = event.target.closest?.('button:enabled');
      if (!button || button === blaze.parentElement) return;
      const count = Math.min(48, Math.ceil(button.offsetWidth / 8));
      const height = Math.min(26, button.offsetHeight * 0.5);
      blaze.replaceChildren();
      for (let i = 0; i < count; i++) {
        const flame = document.createElement('i');
        const position = (i + 0.5) / count;
        const duration = 480 + Math.random() * 420;
        flame.style.left = position * 100 + '%';
        flame.style.height = height * (0.65 + Math.random() * 0.7) * Math.min(1, position * 12, (1 - position) * 12) + 'px';
        flame.style.setProperty('--lean', Math.random() * 28 - 14 + 'deg');
        flame.style.animationDelay = -Math.random() * duration + 'ms';
        flame.style.animationDuration = duration + 'ms';
        blaze.append(flame);
      }
      button.append(blaze);
    }

    function leave(event) {
      // Moving between the icon and label inside one button keeps the fire going.
      if (!blaze.parentElement?.contains(event.relatedTarget)) blaze.remove();
    }

    function click(event) {
      if (
        reduced.matches ||
        event.pointerType === 'touch' ||
        !event.detail ||
        event.target.closest?.('button, input, textarea, select, [contenteditable]')
      ) return;

      const burst = document.createElement('i');
      burst.setAttribute('aria-hidden', 'true');
      burst.className = 'click-sparks';
      burst.style.left = event.clientX + 'px';
      burst.style.top = event.clientY + 'px';
      const count = 16;
      for (let i = 0; i < count; i++) {
        const spark = document.createElement('i');
        spark.style.setProperty('--angle', (i + Math.random() * 0.6) * (360 / count) + 'deg');
        spark.style.setProperty('--reach', 36 + Math.random() * 36 + 'px');
        burst.append(spark);
      }
      bursts.add(burst);
      (event.target.closest('dialog') ?? trail).append(burst);
      burst.animate([{ opacity: 1, offset: 0.55 }, { opacity: 0 }], 480).onfinish = () => {
        burst.remove();
        bursts.delete(burst);
      };
    }

    function move(event) {
      if (
        reduced.matches ||
        event.pointerType !== 'mouse' ||
        event.buttons ||
        event.target.closest?.('dialog, input:not([type=radio]), textarea, [contenteditable]')
      ) {
        last = undefined;
        return;
      }
      const { clientX: x, clientY: y, timeStamp: time } = event;
      if (!last || time - last.time > 90) {
        last = { x, y, time };
        return;
      }
      const dx = x - last.x;
      const dy = y - last.y;
      const distance = Math.hypot(dx, dy);
      if (distance < 3) return;

      // Interpolate fast movements, keeping only the last stretch behind the pointer.
      const count = Math.min(24, Math.ceil(distance / 5));
      const angle = Math.atan2(dy, dx);
      for (let i = count - 1; i >= 0; i--) {
        const t = i * 5 / distance;
        const start = `translate(${x - dx * t}px, ${y - dy * t}px)`;
        const drift = Math.random() * 16 - 8;
        const lift = 7 + Math.random() * 18;
        animations[index]?.cancel();
        animations[index] = trail.children[index].animate(
          [
            { transform: `${start} rotate(${angle}rad)`, opacity: 0.95 },
            {
              transform: `${start} translate(${drift / 4}px, -4px) rotate(${angle}rad) scale(.64)`,
              opacity: 0.8,
              offset: 0.35,
            },
            {
              transform: `${start} translate(${drift}px, -${lift}px) rotate(1.6rad) scale(.06)`,
              opacity: 0,
            },
          ],
          200 + Math.random() * 120,
        );
        index = (index + 1) % capacity;
      }
      last = { x, y, time };
    }

    window.addEventListener('pointermove', move);
    window.addEventListener('pointerover', hover);
    window.addEventListener('pointerout', leave);
    window.addEventListener('click', click, true);
    window.addEventListener('blur', reset);
    reduced.addEventListener('change', reset);
    return () => {
      reset();
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerover', hover);
      window.removeEventListener('pointerout', leave);
      window.removeEventListener('click', click, true);
      window.removeEventListener('blur', reset);
      reduced.removeEventListener('change', reset);
    };
  });
</script>

<div class="cursor-trail" aria-hidden="true" bind:this={trail}>
  {#each Array(capacity) as _}
    <i class="trail-flame"></i>
  {/each}
</div>
