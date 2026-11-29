import { type Routes } from '@angular/router';
export const routes: Routes = [
  {
    path: 'appearance',
    data: { heading: 'Внешний вид' },
    loadComponent: () =>
      import('./pages/appearance/appearance').then((page) => page.AppearancePage),
  },
  {
    path: 'window',
    data: { heading: 'Окно и управление' },
    loadComponent: () =>
      import('./pages/game-window/game-window').then((page) => page.GameWindowPage),
  },
  {
    path: 'binds',
    data: { heading: 'Бинды' },
    loadComponent: () => import('./pages/binds/binds').then((page) => page.BindsPage),
  },
  { path: '**', redirectTo: 'appearance' },
];
