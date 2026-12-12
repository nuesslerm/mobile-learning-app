(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  const update = () => {
    const replies = [...document.querySelectorAll('button[aria-label="Show message actions"]')];
    replies.forEach((reply, index) => {
      reply.toggleAttribute("data-wf-first-reply-actions", replies.length === 2 && index === 0);
      reply.toggleAttribute("data-wf-latest-reply-actions", replies.length === 2 && index === 1);
    });
    const copies = [...document.querySelectorAll('button[aria-label="Copy message"]')];
    document.body.toggleAttribute("data-wf-copy-only", copies.length === 2 &&
      copies.every(copy => copy.parentElement.querySelectorAll("button").length === 1));
    document.body.dataset.wfMessageMenu = [...document.querySelectorAll("[role=menuitem]")]
      .filter(item => item.getClientRects().length > 0)
      .map(item => item.textContent.trim()).sort().join("|");
  };
  eachFrame(update);
  return true;
})()
