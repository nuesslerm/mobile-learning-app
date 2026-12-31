type Carry = { step: 'open' | 'run' | 'close'; page: string; name?: string; hash?: string };

function hashed(text: string): string {
  let hash = 0x811c9dc5;
  for (let at = 0; at < text.length; at += 1) hash = Math.imul(hash ^ text.charCodeAt(at), 0x01000193) >>> 0;
  return hash.toString(16).padStart(8, '0');
}

export async function carryPrograms(data: Carry) {
  const held = figma.root.children.find((page) => page.name === data.page);
  if (data.step === 'open') {
    const page = held ?? figma.createPage();
    page.name = data.page;
    await page.loadAsync();
    for (const old of [...page.children]) old.remove();
    return { page: page.id };
  }
  if (data.step === 'close') {
    const other = figma.root.children.find((page) => page !== held);
    if (held && other) {
      await figma.setCurrentPageAsync(other);
      held.remove();
    }
    return { closed: Boolean(held && other) };
  }
  if (!held) throw new Error(`no page ${data.page}: run open.js and upload the package first`);
  await held.loadAsync();
  const packed = held.findAll((node) => node.type === 'TEXT' && node.name === data.name).pop()?.characters;
  if (packed === undefined) throw new Error(`the page ${data.page} holds no ${data.name}: upload the package first`);
  if (hashed(packed) !== data.hash) throw new Error(`the page ${data.page} holds another ${data.name}: upload this package`);
  const run = new Function('figma', `return (async () => {\n${decodeURIComponent(packed)}\n})();`);
  return await run(figma);
}
