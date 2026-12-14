import { createRoot } from 'react-dom/client';
import { InteractionMapPage, loadInteractionMap } from './adapters/interaction-map/page';
import './adapters/interaction-map/style.css';

const mount = document.getElementById('interaction-map');
if (mount) {
  const resource = new URL('./map.json', window.location.href);
  const pending = loadInteractionMap(resource);
  createRoot(mount).render(<InteractionMapPage resource={resource} pending={pending} />);
}
