import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const text = process.argv[3];
const composer = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';
try {
  const readyDrafts = JSON.stringify(["pUnsent issue draft", "Unsent issue draftp"]);
  await waitFor(`${composer}?.contains(document.activeElement) && ${readyDrafts}.includes(${composer}.innerText.trim())`, 30000);
  const select = {key: "a", code: "KeyA", windowsVirtualKeyCode: 65, nativeVirtualKeyCode: 0, modifiers: 4};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...select, commands: ["selectAll"]});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...select});
  const backspace = {key: "Backspace", code: "Backspace", windowsVirtualKeyCode: 8, nativeVirtualKeyCode: 8};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...backspace, commands: ["deleteBackward"]});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...backspace});
  await waitFor(`${composer}?.innerText.trim() === ""`);
  await evaluate(`(() => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", ${JSON.stringify(text)});
    (${composer}).dispatchEvent(new ClipboardEvent("paste", {clipboardData, bubbles: true, cancelable: true}));
  })()`);
  await waitFor(`${composer}?.innerText.trim() === ${JSON.stringify(text)}`);
  console.log(JSON.stringify({step: "paste-issue-url", bytes: Buffer.byteLength(text)}));
} finally {
  close();
}
