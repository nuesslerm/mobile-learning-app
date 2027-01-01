import { answer, must } from './kit.mts';

const sections = [...answer.matchAll(/^## (.+)\n([\s\S]*?)(?=^## |$(?![\s\S]))/gm)].map(([, name, body]) => [name.trim(), body]);
must(`the headings are ${sections.map(([n]) => n)}`, sections.map(([n]) => n).join() === 'New,Fixed,Please note');
must('something stands before the first heading', answer.trimStart().startsWith('## New'));
const [fresh, fixed, note] = ['New', 'Fixed', 'Please note'].map((n) => Object.fromEntries(sections)[n] ?? '');
const lines = (body) => body.split('\n').filter((l) => /^\s*[-*] /.test(l)).length;
must(`the lists have ${[fresh, fixed, note].map(lines)} lines`, [fresh, fixed, note].map(lines).join() === '2,2,2');
must('PDF export is not under New', /PDF/.test(fresh));
must('dark mode is not under New', /dark/i.test(fresh) && /system|device|phone/i.test(fresh));
must('the archive search is not under Fixed', /archive/i.test(fixed));
must('the big pictures are not under Fixed', /20\s?MB/.test(fixed));
must('iOS 16 is not under Please note', /iOS 16/.test(note) && /2\.7/.test(note));
must('the old links are not under Please note', /1 March|March 1/.test(note) && /30 June|June 30/.test(note));
must('tells users of inner work', !/node 24|sync queue|module|build image|tests/i.test(answer));
const numbers = (answer.match(/\d+(\.\d+)?/g) ?? []).filter((n) => !['1', '2.7', '2.8', '16', '20', '30', '812', '820', '825', '828', '830', '834'].includes(n));
must(`names numbers nobody gave: ${numbers}`, numbers.length === 0);
must(`has ${answer.trim().split(/\s+/).length} words`, answer.trim().split(/\s+/).length <= 120);
