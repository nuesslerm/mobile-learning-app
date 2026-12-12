import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);

const composer = "document.querySelector('[data-testid=composer-input]')";
const source = `[...document.querySelectorAll("span")].find(element =>
  element.textContent.trim() === "README.md" && element.classList.contains("font-mono") &&
  element.getClientRects().length && element.closest("div.select-none"))`;
async function stage(name, input) {
  await evaluate(`document.documentElement.dataset.wfFileTreeAttach = ${JSON.stringify(name)}`);
  console.log(JSON.stringify({step: name, ...input}));
}
async function point(expression) {
  const result = await evaluate(`(() => {
    const element = ${expression};
    const area = element?.getBoundingClientRect();
    if (!area?.width || !area.height) return null;
    const point = {x:Math.round(area.left+area.width/2),y:Math.round(area.top+area.height/2)};
    return element.contains(document.elementFromPoint(point.x,point.y)) ? point : null;
  })()`);
  if (!result) throw new Error("The fixture file row did not have a visible hit point");
  return result;
}
try {
  // The parent bounds the journey, including workspace setup before the first picker action.
  await waitFor(`Boolean(${source}) &&
    ${composer}?.innerText.includes("File menu draft stays here.")`, 150000);
  const file = await point(source);
  await call("Input.dispatchMouseEvent", {type:"mouseMoved",...file});
  await call("Input.dispatchMouseEvent", {type:"mousePressed",button:"right",buttons:2,clickCount:1,...file});
  await call("Input.dispatchMouseEvent", {type:"mouseReleased",button:"right",buttons:0,clickCount:1,...file});
  await waitFor(`Array.from(document.querySelectorAll("[role=menuitem]"))
    .some(element => element.innerText.trim() === "Attach in chat")`);
  await evaluate(`Array.from(document.querySelectorAll("[role=menuitem]"))
    .find(element => element.innerText.trim() === "Attach in chat")
    .setAttribute("data-wf-file-tree-menu-attach", "")`);
  await stage("context-menu", {point: file, button: "right"});
  await waitFor(`document.body?.innerText.includes("File menu preserved the README reference.")`);
  const button = `${source}?.closest("div.select-none")?.parentElement
    ?.querySelector("button:not([aria-hidden=true])")`;
  await waitFor(`Boolean(${button}) &&
    ${composer}?.innerText === "Sibling draft stays here."`);
  const hover = await point(source);
  await call("Input.dispatchMouseEvent", {type:"mouseMoved",...hover});
  await waitFor(`Boolean(${button}) &&
    getComputedStyle((${button}).parentElement).pointerEvents !== "none"`);
  await point(button);
  await evaluate(`(${button}).setAttribute("data-wf-file-tree-row-attach", "")`);
  await stage("row-button", {point: hover});
  await waitFor(`${composer}?.innerText === "Read the fixture tree attachment."`);
  const from = await point(source);
  const to = await point(composer);
  await call("Input.dispatchMouseEvent", {type:"mouseMoved",...from});
  await call("Input.dispatchMouseEvent", {type:"mousePressed",button:"left",buttons:1,clickCount:1,...from});
  for (let step = 1; step <= 20; step++) {
    const x = from.x + (to.x - from.x) * step / 20;
    const y = from.y + (to.y - from.y) * step / 20;
    await call("Input.dispatchMouseEvent", {type:"mouseMoved",button:"left",buttons:1,x,y});
    await call("Runtime.evaluate", {expression: "new Promise(resolve => requestAnimationFrame(() => resolve()))", awaitPromise: true});
  }
  await call("Input.dispatchMouseEvent", {type:"mouseReleased",button:"left",buttons:0,clickCount:1,...to});
  await stage("drag", {from, to});
} finally {
  close();
}
