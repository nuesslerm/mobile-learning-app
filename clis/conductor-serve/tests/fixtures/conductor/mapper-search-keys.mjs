import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, close} = await connectRenderer(process.argv[2]);

async function key(code, key, keyCode, modifiers = 0) {
  const params = {code, key, modifiers, windowsVirtualKeyCode: keyCode, nativeVirtualKeyCode: keyCode};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...params});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...params});
}

const search = `document.querySelector("input[placeholder='Find in messages and thinking']")`;
try {
  await waitFor(`document.body.innerText.includes("Send the two synthetic stream segments.") && document.body.innerText.includes("Fixture stream: second segment.")`);
  await key("KeyF", "f", 70, 4);
  await waitFor(`${search}?.value === "segmentzzzdismiss"`);
  await key("Escape", "Escape", 27);
  await waitFor(`!${search}`);
} finally {
  close();
}
