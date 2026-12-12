import {connectRenderer} from "./mapper-renderer.mjs";

const {call, waitFor, evaluate, close} = await connectRenderer(process.argv[2]);
const mode = process.argv[3];
const composer = 'document.querySelector("[data-testid=composer-input] [contenteditable=true]")';
const home = '!document.querySelector("[role=dialog]")';
const reply = index => `[...document.querySelectorAll("p")].some(p=>p.textContent.trim()==="Fixture received snippet ${index}.")`;
const editing = mode === "team" ? ["Pinned team", "Team first.", "fxold"] : ["Pinned personal", "Personal first.", "pfirst"];

async function key(key, code, windowsVirtualKeyCode, commands = []) {
  const event = {key, code, windowsVirtualKeyCode, modifiers: 4};
  await call("Input.dispatchKeyEvent", {type: "rawKeyDown", ...event, commands});
  await call("Input.dispatchKeyEvent", {type: "keyUp", ...event});
}
async function palette() {
  await key("k", "KeyK", 75);
  await waitFor('Boolean(document.querySelector("input[placeholder=\'Type a command or search...\']"))');
  console.log(JSON.stringify({step: "open-command-palette", key: "Meta+K"}));
}

try {
  if (mode === "team") {
    await waitFor(`${composer}?.contains(document.activeElement) && ${home}`, 30000);
    await palette();
  }
  await waitFor(`${reply(mode === "team" ? 2 : 1)} && ${home}`, 60000);
  await palette();
  for (const [index, field] of ["name", "body", "keyword"].entries()) {
    const element = `document.querySelector("#prompt-snippet-${field}")`;
    await waitFor(`${element}?.value === ${JSON.stringify(editing[index])} && document.activeElement === ${element}`, 30000);
    await key("a", "KeyA", 65, ["selectAll"]);
    await evaluate(`document.body.dataset.wfSnippetField = ${JSON.stringify(field)}`);
    console.log(JSON.stringify({step: "select-snippet-field", field}));
  }
  if (mode === "team") {
    await waitFor(home, 30000);
    await key(";", "Semicolon", 186);
    await waitFor('Boolean(document.querySelector("input[placeholder=\'Search snippets...\']"))');
    await evaluate('document.body.dataset.wfSnippetShortcut = "insert"');
    console.log(JSON.stringify({step: "open-snippet-picker", key: "Meta+;"}));
  }
  await waitFor(`${reply(mode === "team" ? 4 : 2)} && ${home}`, 60000);
  await palette();
} finally {
  close();
}
