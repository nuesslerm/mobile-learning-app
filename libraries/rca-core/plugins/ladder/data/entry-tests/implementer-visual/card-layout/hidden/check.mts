import { must, read } from './kit.mts';

const css = read('card.css').replace(/\/\*[\s\S]*?\*\//g, '');
const wanted = [['card', 'border-radius', '28px'], ['head', 'flex-direction', 'row-reverse'], ['avatar', 'border-radius', '12px'], ['text', 'text-align', 'center'], ['actions', 'justify-content', 'flex-end']];
for (const [rule, property, value] of wanted) {
  const got = css.match(new RegExp(`\\.${rule}\\s*\\{([^}]*)\\}`))?.[1].match(new RegExp(`(?:^|[;\\s])${property}:\\s*([^;]+);`))?.[1].trim();
  must(`.${rule} ${property} is ${got}, not ${value}`, got === value);
}
