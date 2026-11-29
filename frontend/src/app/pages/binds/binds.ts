import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { TuiButton, TuiInput, TuiTextfield } from '@taiga-ui/core';
import { AppState } from '../../app-state';

@Component({
  selector: 'app-binds-page',
  imports: [FormsModule, TuiButton, TuiInput, TuiTextfield],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './binds.html',
  styleUrl: './binds.css',
})
export class BindsPage {
  protected readonly vm = inject(AppState);
}
