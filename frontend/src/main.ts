import { bootstrapApplication } from '@angular/platform-browser';
import { appConfig } from './app/app.config';
import { App } from './app/app';

// Prevent WebView navigation from the mouse back/forward buttons while keeping
// the events available to the key binding controls.
const preventMouseNavigation = (event: MouseEvent): void => {
  if (event.button === 3 || event.button === 4) event.preventDefault();
};
for (const type of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'auxclick'] as const) {
  document.addEventListener(type, preventMouseNavigation, { capture: true });
}
bootstrapApplication(App, appConfig)
  .catch((err) => console.error(err));
