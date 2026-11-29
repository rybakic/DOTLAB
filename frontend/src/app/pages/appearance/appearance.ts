import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { TuiButton, TuiIcon, TuiTextfield } from '@taiga-ui/core';
import { TuiInputNumber, TuiSwitch } from '@taiga-ui/kit';
import { ColorPicker } from '../../color-picker/color-picker';
import { AppState } from '../../app-state';

@Component({
  selector: 'app-appearance-page',
  imports: [FormsModule, TuiButton, TuiIcon, TuiTextfield, TuiInputNumber, TuiSwitch, ColorPicker],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './appearance.html',
  styleUrl: './appearance.css',
})
export class AppearancePage {
  protected readonly vm = inject(AppState);
}
