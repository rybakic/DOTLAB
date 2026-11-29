import { ChangeDetectionStrategy, Component } from '@angular/core';
import { TuiRoot } from '@taiga-ui/core';
import { MainPanel } from './main-panel/main-panel';
import { Sidebar } from './sidebar/sidebar';
import { TuiScrollbar } from '@taiga-ui/core';

@Component({
  selector: 'app-root',
  imports: [TuiRoot, Sidebar, MainPanel, TuiScrollbar],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './app.html',
  styleUrl: './app.css',
})
export class App {}
