import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { TuiButton, TuiDataList, TuiTextfield } from '@taiga-ui/core';
import { TuiChevron, TuiSelect } from '@taiga-ui/kit';
import { AppState } from '../../app-state';

@Component({
  selector: 'app-game-window-page',
  imports: [FormsModule, TuiButton, TuiDataList, TuiTextfield, TuiChevron, TuiSelect],
  changeDetection: ChangeDetectionStrategy.OnPush,
  templateUrl: './game-window.html',
  styleUrl: './game-window.css',
})
export class GameWindowPage {
  protected readonly vm = inject(AppState);
}
