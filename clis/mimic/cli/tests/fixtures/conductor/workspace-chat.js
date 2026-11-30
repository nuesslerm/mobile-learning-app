(() => {
  if (!document.body?.innerText.includes("conductor-fixture")) return false;

  const account = 'button[aria-label="Account menu"]';
  const hideAccount = () => {
    for (const button of document.querySelectorAll(account)) {
      button.style.visibility = "hidden";
    }
  };
  hideAccount();
  new MutationObserver(hideAccount).observe(document.body, {
    childList: true,
    subtree: true,
  });

  const initialPath = location.pathname;
  setInterval(() => {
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
    button.toggleAttribute(
      "data-wf-chat-tap-ready",
      workspaceChanged && !document.querySelector('[role="dialog"]') && button.contains(hit),
    );
  }, 100);
  return true;
})()
