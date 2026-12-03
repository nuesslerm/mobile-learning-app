import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const candidate = `(() => {
  const composer = document.querySelector("[data-testid='composer-input']");
  if (composer?.innerText.trim() !== "@readme") return null;
  const bounds = composer.getBoundingClientRect();
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const row = walker.currentNode.parentElement.closest("button,[role='option'],[role='menuitem'],[data-selected],div[tabindex]");
    if (row?.textContent.trim() !== "README.md") continue;
    const area = row.getBoundingClientRect();
    const x = area.x + area.width / 2;
    const y = area.y + area.height / 2;
    if (area.width && area.height && x > bounds.left && x < bounds.right &&
        y > bounds.top - 320 && row.contains(document.elementFromPoint(x, y))) return {x, y};
  }
  return null;
})()`;

try {
  // The parent bounds the journey, including workspace setup before the first picker action.
  await waitFor(`Boolean(${candidate})`, 150000);
  const point = await evaluate(candidate);
  if (!point) throw new Error("The README suggestion no longer has a visible hit point");
  await call("Input.dispatchMouseEvent", {type:"mousePressed",button:"left",buttons:1,clickCount:1,...point});
  await call("Input.dispatchMouseEvent", {type:"mouseReleased",button:"left",buttons:0,clickCount:1,...point});
} finally {
  close();
}
