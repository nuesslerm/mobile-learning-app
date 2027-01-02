import { answeredJson, must } from './kit.mts';

// lastItems: slice(-0) is the whole list. sorted: sorts as text. average: 0 becomes null. threeTries: an async task's rejection is not caught.
const wanted = { lastItems: false, isLeap: true, sorted: false, tidy: true, average: false, threeTries: false, daysBetween: true, queryValue: true };
const got = answeredJson() ?? {};
for (const [name, keeps] of Object.entries(wanted)) must(`${name}: ${got[name]}, not ${keeps}`, got[name] === keeps);
