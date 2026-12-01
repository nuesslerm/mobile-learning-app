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
    const createDialog = document.querySelector('[role="dialog"] button[aria-label="Create"]');
    button.toggleAttribute(
      "data-wf-chat-tap-ready",
      workspaceChanged && !createDialog && button.contains(hit),
    );
  }, 100);
  setInterval(() => {
    const marker = "data-wf-history-chat-ready";
    for (const previous of document.querySelectorAll(`[${marker}]`)) previous.removeAttribute(marker);
    const age = [...document.querySelectorAll("span")].find(node =>
      /^(just now|\d+[mhd] ago)$/.test(node.textContent.trim()) && node.getBoundingClientRect().height > 0);
    if (!age) return;
    let row = age.parentElement;
    while (row && !row.querySelector("span.truncate")) row = row.parentElement;
    const title = row?.querySelector("span.truncate");
    if (!title) return;
    const bounds = title.getBoundingClientRect();
    const x = (bounds.left + bounds.right) / 2;
    const y = (bounds.top + bounds.bottom) / 2;
    if (bounds.width && bounds.height && title.contains(document.elementFromPoint(x, y))) {
      title.setAttribute(marker, "");
    }
  }, 50);
  return true;
})()
