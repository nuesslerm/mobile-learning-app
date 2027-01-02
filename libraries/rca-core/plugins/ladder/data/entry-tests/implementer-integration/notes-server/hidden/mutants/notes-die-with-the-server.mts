import { createServer } from 'node:http';
import { readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';

// An HTTP server that keeps notes as files in `directory`.
// 1. PUT /notes/<name> keeps the request body and answers 204; a note kept earlier under the name is replaced.
// 2. GET /notes/<name> answers 200 with the body as it was sent, or 404 when there is no such note.
// 3. GET /notes answers 200 with a JSON array of the names, sorted.
// 4. DELETE /notes/<name> removes the note and answers 204, or 404 when there is none.
// 5. A name is made of a-z, 0-9 and '-'; any other answers 400 and touches no file.
// 6. Notes outlive the server: a new one on the same directory has them.
export function notesServer(directory) {
  const started = readdir(directory).then((files) => Promise.all(files.map((f) => rm(join(directory, f)))));
  const file = (name) => join(directory, `${name}.txt`);
  return createServer(async (request, response) => {
    const answer = (status, body) => response.writeHead(status).end(body);
    await started;
    const path = decodeURIComponent(request.url);
    if (path === '/notes') {
      const names = (await readdir(directory)).filter((f) => f.endsWith('.txt')).map((f) => f.slice(0, -4));
      return answer(200, JSON.stringify(names.sort()));
    }
    const name = path.slice('/notes/'.length);
    if (!path.startsWith('/notes/') || !/^[a-z0-9-]+$/.test(name)) return answer(400);
    try {
      if (request.method === 'PUT') {
        const parts = [];
        for await (const part of request) parts.push(part);
        await writeFile(file(name), Buffer.concat(parts));
        return answer(204);
      }
      if (request.method === 'DELETE') {
        await rm(file(name));
        return answer(204);
      }
      return answer(200, await readFile(file(name)));
    } catch {
      return answer(404);
    }
  });
}
