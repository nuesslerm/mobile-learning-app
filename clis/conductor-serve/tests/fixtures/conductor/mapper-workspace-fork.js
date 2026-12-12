(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  const selector = "a[data-testid='left-sidebar-workspace-item']";
  let source;
  eachFrame(() => {
    const links = [...document.querySelectorAll(selector)];
    if (!source && links.length === 1 && location.pathname.includes("/workspace/")) {
      source = links[0].getAttribute("href");
    }
    const actions = document.querySelector("button[aria-label='Show message actions']");
    if (actions) {
      // The arriving checkpoint badge moves the menu button sideways after the Git ref exists.
      const button = actions.getBoundingClientRect();
      const checkpointVisible = [...document.querySelectorAll("span,button")].some(element => {
        if (!element.textContent.includes("checkpoint-fixture.txt")) return false;
        const chip = element.getBoundingClientRect();
        const middle = button.top + button.height / 2;
        return chip.width > 0 && chip.right <= button.left && chip.top <= middle && middle < chip.bottom;
      });
      actions.toggleAttribute("data-wf-checkpoint-actions", checkpointVisible);
    }
    for (const link of links) {
      link.toggleAttribute("data-wf-fork-source", source && link.getAttribute("href") === source);
    }
  });
  return true;
})()
