export function ignite(host, height) {
  const blaze = document.createElement('i');
  blaze.className = 'blaze';
  blaze.setAttribute('aria-hidden', 'true');
  const labelled = host.matches('label, .entry');
  const count = Math.min(48, Math.ceil(host.offsetWidth / 8));
  for (let i = 0; i < count; i++) {
    const flame = document.createElement('i');
    const position = (i + 0.5) / count;
    const duration = 480 + Math.random() * 420;
    flame.style.left = position * 100 + '%';
    const taper = Math.min(1, position * 12, (1 - position) * 12);
    const clearance = labelled ? Math.min(1, 0.3 + position ** 2 * 2) : 1;
    flame.style.height = height * (0.65 + Math.random() * 0.7) * taper * clearance + 'px';
    flame.style.setProperty('--lean', Math.random() * 28 - 14 + 'deg');
    flame.style.animationDelay = -Math.random() * duration + 'ms';
    flame.style.animationDuration = duration + 'ms';
    blaze.append(flame);
  }
  host.append(blaze);
  return blaze;
}

export function flare(field) {
  const fire = field.parentElement.querySelector('.field-blaze');
  if (!fire) return;
  for (const animation of fire.getAnimations()) animation.cancel();
  fire.animate(
    [
      { transform: 'scaleY(1.75)', opacity: 1 },
      { transform: 'scaleY(1)' },
    ],
    { duration: 360, easing: 'ease-out' },
  );
}

export function fieldFlames(shell, enabled) {
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  let fire;

  function clear() {
    fire?.remove();
    fire = undefined;
  }
  function focus({ target }) {
    clear();
    if (!enabled || reduced.matches) return;
    if (!target.matches('textarea, input:not([type=checkbox], [type=radio])')) return;
    const host = target.parentElement;
    fire = ignite(host, host.matches('.word-cell') ? 7 : 15);
    fire.classList.add('field-blaze');
    if (host.matches('label')) fire.style.bottom = target.offsetHeight + 'px';
  }
  function edit({ target }) {
    if (fire && target === document.activeElement) flare(target);
  }
  shell.addEventListener('focusin', focus);
  shell.addEventListener('focusout', clear);
  shell.addEventListener('input', edit);
  reduced.addEventListener('change', clear);
  return {
    update(active) {
      enabled = active;
      if (!enabled) clear();
    },
    destroy() {
      clear();
      shell.removeEventListener('focusin', focus);
      shell.removeEventListener('focusout', clear);
      shell.removeEventListener('input', edit);
      reduced.removeEventListener('change', clear);
    },
  };
}
