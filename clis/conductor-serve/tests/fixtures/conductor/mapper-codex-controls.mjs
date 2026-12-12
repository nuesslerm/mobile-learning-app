import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const composer = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';

async function chord(step, key, code, windowsVirtualKeyCode, modifiers, nativeVirtualKeyCode) {
  const event = {key, code, modifiers, windowsVirtualKeyCode, nativeVirtualKeyCode};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...event});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...event});
  console.log(JSON.stringify({step, key: code, modifiers}));
}

try {
  const waitDraft = prompt => waitFor(
    `${composer}?.contains(document.activeElement) && ${composer}.innerText.trim() === ${JSON.stringify(prompt)}`, 30000);
  await waitDraft("Plan hotkeys.");
  await chord("cycle-effort", "/", "Slash", 191, 12, 44);
  await chord("enable-fast", "E", "KeyE", 69, 12, 14);
  await chord("enter-plan", "Tab", "Tab", 9, 8, 48);
  await evaluate('document.body.dataset.wfCodexControls = "plan"');
  await waitDraft("Normal hotkeys.");
  await chord("disable-fast", "E", "KeyE", 69, 12, 14);
  await chord("exit-plan", "Tab", "Tab", 9, 8, 48);
  await evaluate('document.body.dataset.wfCodexControls = "default"');
} finally {
  close();
}
