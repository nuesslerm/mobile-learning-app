const isObject = (v) => typeof v === 'object' && v !== null && !Array.isArray(v);

function lineProblems(line, at) {
  if (!isObject(line)) return [`lines[${at}] is no object`];
  const found = Object.keys(line).filter((k) => !['sku', 'quantity', 'unitCents'].includes(k)).map((k) => `lines[${at}].${k} is not known`);
  if (typeof line.sku !== 'string' || line.sku === '') found.push(`lines[${at}].sku`);
  if (!Number.isInteger(line.quantity) || line.quantity < 1) found.push(`lines[${at}].quantity`);
  if (!Number.isInteger(line.unitCents) || line.unitCents < 0) found.push(`lines[${at}].unitCents`);
  return found;
}

export function problems(reply) {
  if (!isObject(reply)) return ['the reply is no object'];
  const found = Object.keys(reply).filter((k) => !['id', 'status', 'lines', 'totalCents', 'paidAt'].includes(k)).map((k) => `${k} is not known`);
  if (typeof reply.id !== 'string' || !/^ord_[a-z0-9]{8}$/.test(reply.id)) found.push('id');
  if (!['open', 'paid', 'cancelled'].includes(reply.status)) found.push('status');
  if (!Array.isArray(reply.lines) || reply.lines.length === 0) return [...found, 'lines'];
  const lines = reply.lines.flatMap(lineProblems);
  if (!Number.isInteger(reply.totalCents)) found.push('totalCents');
  else if (lines.length === 0 && reply.totalCents !== reply.lines.reduce((sum, l) => sum + l.quantity * l.unitCents, 0)) found.push('totalCents is not the sum');
  const utc = typeof reply.paidAt === 'string' && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z$/.test(reply.paidAt) && !Number.isNaN(Date.parse(reply.paidAt));
  if (reply.status === 'paid' ? !utc : 'paidAt' in reply) found.push('paidAt');
  return [...found, ...lines];
}
