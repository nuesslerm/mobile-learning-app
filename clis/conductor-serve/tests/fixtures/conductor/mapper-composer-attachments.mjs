import {readFile} from "node:fs/promises";
import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const config = JSON.parse(await readFile(process.argv[3], "utf8"));
const png = (await readFile(config.files[1])).toString("base64");
const composer = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';
const draft = text => `${composer}?.innerText.includes(${JSON.stringify(text)})`;
const reply = text => `document.body?.innerText.includes(${JSON.stringify(text)})`;
const preview = `[...document.querySelectorAll("[role=dialog] img, [data-radix-popper-content-wrapper] img")]
  .some(img => img.naturalWidth === 1 && img.naturalHeight === 1 && img.getClientRects().length)`;

async function phase(name, input) {
  await evaluate(`document.body.dataset.wfAttachmentInput = ${JSON.stringify(name)}`);
  console.log(JSON.stringify({step: name, ...input}));
}
async function drag(types) {
  const point = await evaluate(`(() => {
    const rect = (${composer}).getBoundingClientRect();
    return {x: Math.round(rect.left + rect.width / 2), y: Math.round(rect.top + rect.height / 2)};
  })()`);
  const data = {items: [], files: config.files, dragOperationsMask: 1};
  for (const type of types) await call("Input.dispatchDragEvent", {type, ...point, data});
  return point;
}
async function paste(data, file = false) {
  await evaluate(`(() => {
    const clipboardData = new DataTransfer();
    const data = ${JSON.stringify(data)};
    if (${file}) {
      clipboardData.items.add(new File([Uint8Array.from(atob(data), byte => byte.charCodeAt(0))],
        "clipboard-image.png", {type:"image/png"}));
    } else {
      clipboardData.setData("text/plain", data);
    }
    (${composer}).dispatchEvent(new ClipboardEvent("paste", {clipboardData, bubbles: true, cancelable: true}));
  })()`);
}
async function key(key, code, virtualKey, modifiers, command) {
  const params = {key, code, modifiers, windowsVirtualKeyCode: virtualKey, nativeVirtualKeyCode: virtualKey};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...params, commands: [command]});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...params});
}
try {
  await waitFor(draft("Inspect dropped files."), 150000);
  await phase("drop-cancelled", {point: await drag(["dragEnter", "dragOver", "dragCancel"])});
  await waitFor(draft(config.scenarios[1][0]), 30000);
  await phase("dropped", {point: await drag(["dragEnter", "dragOver", "drop"])});
  await waitFor(`${reply(config.scenarios[1][1])} && ${composer}?.contains(document.activeElement)`, 30000);
  await paste(config.short);
  await waitFor(`${composer}?.innerText.trim().replace(/\\n+/g,"\\n") === ${JSON.stringify(config.short)}`);
  await phase("short-paste", {bytes: Buffer.byteLength(config.short)});
  await waitFor(`${composer}?.innerText.trim().endsWith("- retained hyphe")`);
  await key("a", "KeyA", 65, 4, "selectAll");
  await key("Backspace", "Backspace", 8, 0, "deleteBackward");
  await waitFor(`${composer}?.innerText.trim() === ""`);
  await phase("short-cleared", {keys: ["Meta+a", "Backspace"]});
  await paste(config.long);
  await phase("long-paste", {bytes: Buffer.byteLength(config.long)});
  await waitFor(draft(config.scenarios[2][0]), 30000);
  await paste(png, true);
  await phase("image-paste", {bytes: Buffer.from(png, "base64").length});
  await waitFor(preview, 30000);
  await phase("preview-decoded", {width: 1, height: 1});
  await waitFor(`!(${preview})`);
  await phase("preview-dismissed");
} finally {
  close();
}
