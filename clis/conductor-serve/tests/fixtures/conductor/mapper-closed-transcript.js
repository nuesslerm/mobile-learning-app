(() => {
  const eachFrame = fn => { const tick = () => { fn(); requestAnimationFrame(tick); }; requestAnimationFrame(tick); };
  const update = () => {
    const heading = [...document.querySelectorAll("span,div,p")]
      .find(node => node.textContent.trim() === "Add chat transcripts:" && node.getBoundingClientRect().height > 0);
    if (!heading) return;
    const rect = heading.getBoundingClientRect();
    const label = [...document.querySelectorAll("span")].find(node => {
      const bounds = node.getBoundingClientRect();
      return node.textContent.trim() && bounds.x > rect.x && bounds.x < rect.x + 180 &&
        bounds.top > rect.bottom && bounds.bottom < rect.bottom + 50 && bounds.height > 0;
    });
    if (label) label.dataset.wfTranscriptSuggestion = "true";
  };
  eachFrame(update);
  return true;
})()
