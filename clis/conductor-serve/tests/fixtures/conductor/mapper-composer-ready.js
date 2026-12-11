(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  if (!document.body?.innerText.includes("conductor-fixture")) return false;
  const check = () => {
    const composer = document.querySelector("[data-testid='composer-input']");
    if (!composer) return;
    const bounds = composer.getBoundingClientRect();
    const hit = document.elementFromPoint(
      (bounds.left + bounds.right) / 2,
      (bounds.top + bounds.bottom) / 2,
    );
    composer.toggleAttribute("data-wf-composer-ready", composer.contains(hit));
  };
  check();
  eachFrame(check);
  return true;
})()
