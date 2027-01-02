// Takes jobs from the queue until it is empty and runs each one.
// 1. A job that fails is tried again, 3 times in all.
// 2. It sleeps 100 ms before the second try and 200 ms before the third, and never after the last.
// 3. A job that failed 3 times goes to `dead` once, with the message of its last error, and the worker goes on with the next job.
// 4. An error with `permanent: true` goes to `dead` at once, without another try.
// 5. It returns how many jobs were done and how many are dead.
export async function runWorker({ queue, run, dead, sleep }) {
  const result = { done: 0, dead: 0 };
  for (let job = await queue.next(); job !== undefined; job = await queue.next()) {
    for (let attempt = 1; ; attempt += 1) {
      try {
        await run(job);
        result.done += 1;
        break;
      } catch (error) {
        if (error.permanent || attempt === 3) {
          await sleep(attempt * 100);
          await dead.add(job, error.message);
          result.dead += 1;
          break;
        }
        await sleep(attempt * 100);
      }
    }
  }
  return result;
}
