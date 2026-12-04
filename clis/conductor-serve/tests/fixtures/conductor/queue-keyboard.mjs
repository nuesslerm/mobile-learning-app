import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const mode = process.argv[3];
const editor = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';
const queue = 'document.querySelector(\'[aria-label="Queued messages"]\')';
const rows = `${queue}?.querySelectorAll('[role=option]')`;
const draft = "This draft stays unsent.";

async function focused(text) {
  await waitFor(`${editor}?.contains(document.activeElement) && ${editor}.innerText.trim() === ${JSON.stringify(text)}`, 30000);
}

const virtualKeys = {ArrowUp: 38, ArrowDown: 40, Home: 36, End: 35, Escape: 27, e: 69, Backspace: 8, Enter: 13};

async function press(step, key, modifiers = 0) {
  const code = key === "e" ? "KeyE" : key;
  const event = {key, code, windowsVirtualKeyCode: virtualKeys[key], modifiers};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...event});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...event});
  console.log(JSON.stringify({step, key: code, modifiers}));
}

async function select(step, key, index) {
  await press(step, key);
  await selected(step, index);
}

async function selected(step, index) {
  await waitFor(`(() => {
    const list = ${queue};
    const row = (${rows})?.[${index}];
    return !!row && document.activeElement === list && list.getAttribute('aria-activedescendant') === row.id;
  })()`);
  console.log(JSON.stringify({step, selectedRow: index + 1}));
}

try {
  await focused(draft);
  if (mode === "keyboard") {
    await select("enter-queue", "ArrowUp", 1);
    await select("previous-row", "ArrowUp", 0);
    await select("next-row", "ArrowDown", 1);
    await select("first-row", "Home", 0);
    await select("last-row", "End", 1);
    await press("return-to-draft", "Escape");
    await focused(draft);
    await select("reenter-queue", "ArrowUp", 1);
    await press("open-edit", "e");
    await focused("Discard this queued draft.");
    await press("cancel-edit", "Escape");
    await waitFor(`${editor}?.innerText.trim() === ${JSON.stringify(draft)}`);
    await selected("restore-queue-focus", 1);
    await press("delete-last", "Backspace");
    await waitFor(`(${rows})?.length === 1`);
    if (await evaluate(`document.activeElement !== ${queue}`)) await select("select-steer", "ArrowUp", 0);
    else await select("select-steer", "Home", 0);
    await press("steer-first", "Enter");
  } else {
    await select("enter-queue", "ArrowUp", 0);
    await press("open-edit", "e");
    await focused("Steer this fixture. Revised.");
    await press("save-edit", "Enter");
    await waitFor(`(${rows})?.[0]?.textContent.includes('Steer this fixture. Revised.')`);
    if (await evaluate(`document.activeElement !== ${queue}`)) await select("select-saved", "ArrowUp", 0);
    await press("reopen-edit", "e");
    await focused("Steer this fixture. Revised.");
    await evaluate('document.body.dataset.wfQueueKeyboard = "revising"');
    await focused("Steer this fixture. Revised. Again.");
    await press("save-and-steer", "Enter", 4);
  }
  await evaluate('document.body.dataset.wfQueueKeyboard = "done"');
} finally {
  close();
}
