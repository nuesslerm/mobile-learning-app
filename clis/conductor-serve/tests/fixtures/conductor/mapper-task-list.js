(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  const check = () => {
    for (const element of document.querySelectorAll("div[class~='group/collapsible'] span")) {
      if (!/^[0-9]+\/[0-9]+ completed$/.test(element.textContent.trim())) continue;
      const {x, y, width, height} = element.getBoundingClientRect();
      const hit = document.elementFromPoint(x + width / 2, y + height / 2);
      const moving = document.getAnimations().some(animation =>
        animation.playState === "running" &&
        animation.effect?.getTiming().iterations !== Infinity &&
        animation.effect?.target?.contains(element)
      );
      element.toggleAttribute("data-wf-task-summary-ready", element.contains(hit) && !moving);
    }
  };
  check();
  eachFrame(check);
  return true;
})()
