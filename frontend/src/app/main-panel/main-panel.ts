import { ChangeDetectionStrategy, Component, computed, inject } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router, RouterOutlet } from '@angular/router';
import { TuiButton, TuiNotification } from '@taiga-ui/core';
import { TuiSwitch } from '@taiga-ui/kit';
import { AppState } from '../app-state';

@Component({
  selector: 'main[appMainPanel]',
  imports: [RouterOutlet, FormsModule, TuiButton, TuiNotification, TuiSwitch],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './main-panel.html',
  styleUrl: './main-panel.css',
})
export class MainPanel {
  protected readonly vm = inject(AppState);
  private readonly router = inject(Router);
  protected readonly heading = computed(() => {
    if (!this.router.lastSuccessfulNavigation()) return '';
    return this.router.routerState.snapshot.root.firstChild?.data['heading'] ?? '';
  });
}
