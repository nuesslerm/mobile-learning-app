(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  if (!document.body?.innerText.includes("conductor-fixture")) return false;

  const account = 'button[aria-label="Account menu"]';
  const hideAccount = () => {
    for (const button of document.querySelectorAll(account)) {
      if (!window.__wfShowAccountMenu) button.style.visibility = "hidden";
    }
  };
  hideAccount();
  new MutationObserver(hideAccount).observe(document.body, {
    childList: true,
    subtree: true,
  });

  const initialPath = location.pathname;
  eachFrame(() => {
    const selector = '[role="tablist"]:has([aria-label^="Close chat"]) button:has(svg.lucide-plus)';
    const button = document.querySelector(selector);
    if (!button) return;

    const bounds = button.getBoundingClientRect();
    const hit = document.elementFromPoint(
      bounds.x + bounds.width / 2,
      bounds.y + bounds.height / 2,
    );
    const workspaceChanged =
      location.pathname.includes("/workspace/") && location.pathname !== initialPath;
    const createDialog = document.querySelector('[role="dialog"] button[aria-label="Create"]');
    button.toggleAttribute(
      "data-wf-chat-tap-ready",
      workspaceChanged && !createDialog && button.contains(hit),
    );
  });
  eachFrame(() => {
    const marker = "data-wf-history-chat-ready";
    for (const previous of document.querySelectorAll(`[${marker}]`)) previous.removeAttribute(marker);
    const rows = document.querySelectorAll(".popup-motion button:has(span.truncate)");
    for (const row of rows) {
      const popup = row.closest(".popup-motion");
      if (popup.getAnimations().some(animation => animation.pending || animation.playState === "running")) continue;
      const bounds = row.getBoundingClientRect();
      const hit = document.elementFromPoint(bounds.x + bounds.width / 2, bounds.y + bounds.height / 2);
      if (bounds.width && bounds.height && row.contains(hit)) row.setAttribute(marker, "");
    }
  });
  return true;
})()
