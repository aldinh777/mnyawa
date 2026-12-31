<script>
  import { onMount } from 'svelte';
  import { ignite } from './flames.js';

  let { sparks = true } = $props();
  let trail;
  const capacity = 48;
  const emberSpacing = 48;
  const embers = $state(Array(24).fill(null));

  function scatter(node, angle) {
    if (angle === undefined) return;
    node.style.rotate = angle + 'rad';
    node.style.setProperty('--travel', -(40 + Math.random() * 80) + 'px');
    node.style.setProperty('--bend', Math.random() * 70 - 35 + 'deg');
    node.style.animationDuration = 1.6 + Math.random() * 0.8 + 's';
  }

  onMount(() => {
    const reduced = matchMedia('(prefers-reduced-motion: reduce)');
    let last;
    const animations = [];
    const bursts = new Set();
    let blaze;
    let index = 0;
    let emberIndex = 0;
    let untilEmber = emberSpacing / 2;

    function reset() {
      last = undefined;
      for (const animation of animations) animation.cancel();
      animations.length = 0;
      index = 0;
      embers.fill(null);
      untilEmber = emberSpacing / 2;
      for (const burst of bursts) burst.remove();
      bursts.clear();
      blaze?.remove();
    }

    function hover(event) {
      if (reduced.matches || event.pointerType !== 'mouse') return;
      const button = event.target.closest?.('button:enabled');
      if (!button || button === blaze?.parentElement) return;
      blaze?.remove();
      blaze = ignite(button, Math.min(26, button.offsetHeight * 0.5));
    }

    function leave(event) {
      // Moving between the icon and label inside one button keeps the fire going.
      if (blaze && !blaze.parentElement?.contains(event.relatedTarget)) blaze.remove();
    }

    // Native clicks cover taps and exclude scrolling gestures.
    function click(event) {
      if (
        !sparks ||
        reduced.matches ||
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

    function endTouch() {
      last = undefined;
    }

    // Passive touch events continue after native scrolling cancels pointer events.
    function touch(event) {
      if (event.type === 'touchstart') endTouch();
      if (event.touches.length !== 1) return endTouch();
      follow(event.touches[0], event.timeStamp);
    }

    function move(event) {
      if (event.pointerType !== 'mouse') return;
      if (event.buttons) {
        last = undefined;
        return;
      }
      follow(event, event.timeStamp);
    }

    function follow({ clientX: x, clientY: y, target }, time) {
      if (
        reduced.matches ||
        target.closest?.('dialog, input:not([type=radio]), textarea, [contenteditable]')
      ) {
        last = undefined;
        return;
      }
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
      // Space embers by distance so pointer event frequency doesn't change the density.
      const stretch = Math.min(distance, count * 5);
      for (; untilEmber <= stretch; untilEmber += emberSpacing) {
        const t = (stretch - untilEmber) / distance;
        embers[emberIndex] = {
          x: x - dx * t,
          y: y - dy * t,
          angle: Math.random() * 2 * Math.PI,
        };
        emberIndex = (emberIndex + 1) % embers.length;
      }
      untilEmber -= stretch;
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
    window.addEventListener('touchstart', touch, { passive: true });
    window.addEventListener('touchmove', touch, { passive: true });
    window.addEventListener('touchend', endTouch, { passive: true });
    window.addEventListener('touchcancel', endTouch, { passive: true });
    window.addEventListener('pointerover', hover);
    window.addEventListener('pointerout', leave);
    window.addEventListener('click', click, true);
    window.addEventListener('blur', reset);
    reduced.addEventListener('change', reset);
    return () => {
      reset();
      window.removeEventListener('pointermove', move);
      window.removeEventListener('touchstart', touch);
      window.removeEventListener('touchmove', touch);
      window.removeEventListener('touchend', endTouch);
      window.removeEventListener('touchcancel', endTouch);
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
  {#each embers as ember}
    {#key ember}
      <i
        class:ember={!!ember}
        style:left={ember && ember.x + 'px'}
        style:top={ember && ember.y + 'px'}
        use:scatter={ember?.angle}
      ></i>
    {/key}
  {/each}
</div>
