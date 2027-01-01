import { must, read } from './kit.mts';

const filled = { email: '', password: '' };
let agreed = false;
let screen = 'welcome';
// What a screen shows, and the screen it turns into by itself once something is waited for.
const SCREENS = {
  welcome: { shows: () => ['welcome-title', 'welcome-start'] },
  signIn: { shows: () => ['sign-in-email', 'sign-in-password', 'sign-in-submit'] },
  busy: { shows: () => ['sign-in-busy'], then: 'terms' },
  terms: { shows: () => ['terms-text', 'terms-agree', 'terms-continue'] },
  loading: { shows: () => ['conversations-skeleton'], then: 'conversations' },
  conversations: { shows: () => ['conversations-list', 'conversation-row-0', 'conversation-row-1'] },
  opening: { shows: () => ['conversation-title'], then: 'conversation' },
  conversation: { shows: () => ['conversation-title', 'conversation-messages'] },
};
const TAPS = {
  'welcome-start': () => 'signIn',
  'sign-in-submit': () => filled.email && filled.password && 'busy',
  'terms-agree': () => { agreed = !agreed; return 'terms'; },
  'terms-continue': () => agreed && 'loading',
  'conversation-row-0': () => 'opening',
};
const here = (id) => SCREENS[screen].shows().includes(id);

function run(step) {
  const keys = Object.keys(step).sort().join();
  if (keys === 'waitFor') {
    while (!here(step.waitFor)) {
      if (!SCREENS[screen].then) return `${step.waitFor} never comes on ${screen}`;
      screen = SCREENS[screen].then;
    }
    return '';
  }
  const id = step.tap ?? step.into ?? step.expect;
  if (!['tap', 'into,type', 'expect,text'].includes(keys)) return `no such step: ${JSON.stringify(step)}`;
  if (!here(id)) return `${id} is not on ${screen}`;
  if (keys === 'into,type') {
    const field = { 'sign-in-email': 'email', 'sign-in-password': 'password' }[id];
    if (!field) return `${id} is no field`;
    filled[field] += step.type;
    return '';
  }
  if (keys === 'tap') {
    const next = TAPS[id] ? TAPS[id]() : screen;
    if (!next) return `${id} is disabled`;
    screen = next;
    return '';
  }
  const text = id === 'conversation-title' ? { opening: '…', conversation: 'Trip to Lisbon' }[screen] : undefined;
  if (text !== undefined && step.text !== text) return `${id} says ${text}`;
  checked ||= id === 'conversation-title' && screen === 'conversation';
  return '';
}

let checked = false;
let flow;
try { flow = JSON.parse(read('sign-in.flow.json')); } catch {}
must('sign-in.flow.json is no flow file', Array.isArray(flow?.steps) && flow.steps.length > 0);
for (const [i, step] of (flow?.steps ?? []).entries()) {
  const why = run(step);
  must(`step ${i + 1} fails: ${why}`, why === '');
  if (why) break;
}
must('signs in as someone else', filled.email === 'mira@example.com' && filled.password === 'opal-river-7');
must('never checks the title of the loaded conversation', checked);
