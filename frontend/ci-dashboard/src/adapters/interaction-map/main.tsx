import { createRoot } from 'react-dom/client';
import { installDashboardTracing } from '../tracing';
import { InteractionMapPage, loadInteractionMap } from './page';
import './style.css';

const mount = document.getElementById('interaction-map');
if (mount) {
  installDashboardTracing();
  const resource = new URL('./map.json', window.location.href);
  const pending = loadInteractionMap(resource);
  createRoot(mount).render(<InteractionMapPage resource={resource} pending={pending} />);
}
