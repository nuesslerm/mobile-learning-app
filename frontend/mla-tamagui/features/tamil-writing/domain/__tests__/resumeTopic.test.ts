import { describe, expect, it } from 'vitest';

import { resumeTopic, type Section, type Task } from '../lessons/course';

const task = (id: string): Task => ({ id, number: 1, title: id, difficulty: 'Easy', exercises: [] });
const sections: Section[] = [{ id: 's', title: 'Start', topics: [
  { id: 'greetings', title: 'Greetings', tasks: [task('a'), task('b'), task('c')] },
  { id: 'numbers', title: 'Numbers', tasks: [task('d')] },
] }];
const done = { answers: {}, completed: true };

describe('resumeTopic', () => {
  it('given a topic with a task open, when asked what to continue, then it names the topic, that task and how many are done', () => {
    const resume = resumeTopic(sections, { active: { greetings: 'c' }, tasks: { a: done } });

    expect([resume?.topic.id, resume?.task.id, resume?.done, resume?.total]).toEqual(['greetings', 'c', 1, 3]);
  });

  it('given nothing opened yet, when asked what to continue, then there is nothing', () => {
    expect(resumeTopic(sections, { active: {}, tasks: {} })).toBeUndefined();
  });

  it('given an opened topic with every task done, when asked what to continue, then there is nothing', () => {
    expect(resumeTopic(sections, { active: { numbers: 'd' }, tasks: { d: done } })).toBeUndefined();
  });
});
