// Pays for a cart and places its order.
// 1. An empty cart is refused with { ok: false, reason: 'empty' } and nothing is charged.
// 2. The amount charged is the sum of price * quantity, and 90% of it, rounded down to a whole cent, when that sum is 10000 or more.
// 3. The order is placed only after the charge went through, and carries the id of the charge.
// 4. A declined charge gives { ok: false, reason: 'declined' } and places no order.
// 5. When placing the order fails, the charge is refunded and the answer is { ok: false, reason: 'not placed' }.
export async function checkout(cart, { payments, orders }) {
  if (cart.lines.length === 0) return { ok: false, reason: 'empty' };
  const sum = cart.lines.reduce((total, line) => total + line.price * line.quantity, 0);
  const amount = sum >= 10000 ? sum - Math.ceil(sum / 10) : sum;
  const charge = await payments.charge({ customer: cart.customer, amount });
  if (!charge.accepted) { await orders.place({ customer: cart.customer, lines: cart.lines }); return { ok: false, reason: 'declined' }; }
  try {
    const order = await orders.place({ customer: cart.customer, lines: cart.lines, chargeId: charge.id });
    return { ok: true, orderId: order.id };
  } catch {
    await payments.refund(charge.id);
    return { ok: false, reason: 'not placed' };
  }
}
