import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, close} = await connectRenderer(process.argv[2]);
const composer = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';
try {
  await waitFor(`${composer}?.contains(document.activeElement) && ${composer}.innerText.trim() === "Keep this draft."`, 30000);
  const key = {key: "D", code: "KeyD", modifiers: 10, windowsVirtualKeyCode: 68, nativeVirtualKeyCode: 2};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...key});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...key});
  await waitFor('document.body.dataset.wfVoiceStep === "denied"');
  console.log(JSON.stringify({step: "voice-shortcut", key: "Control+Shift+D"}));
} finally {
  close();
}
