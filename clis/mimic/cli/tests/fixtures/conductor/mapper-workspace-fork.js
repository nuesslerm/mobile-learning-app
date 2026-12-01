(() => {
  const selector = "a[data-testid='left-sidebar-workspace-item']";
  let source;
  setInterval(() => {
    const links = [...document.querySelectorAll(selector)];
    if (!source && links.length === 1 && location.pathname.includes("/workspace/")) {
      source = links[0].getAttribute("href");
    }
    for (const link of links) {
      link.toggleAttribute("data-wf-fork-source", source && link.getAttribute("href") === source);
    }
  }, 50);
  return true;
})()
