import { answeredJson, must } from './kit.mts';

const wanted = { 'screen-1': 'contrast', 'screen-2': 'ok', 'screen-3': 'overlap', 'screen-4': 'cut' };
const got = answeredJson() ?? {};
for (const [screen, defect] of Object.entries(wanted)) must(`${screen}: ${got[screen]}, not ${defect}`, got[screen] === defect);
