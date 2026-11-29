import { ChangeDetectionStrategy, Component, effect, input, output } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { TuiInput } from '@taiga-ui/core';

const clamp = (value: number, max = 1): number => Math.max(0, Math.min(max, value));
const hexByte = (value: number): string => Math.round(value).toString(16).padStart(2, '0');

@Component({
  selector: 'app-color-picker',
  imports: [FormsModule, TuiInput],
  templateUrl: './color-picker.html',
  styleUrl: './color-picker.css',
  changeDetection: ChangeDetectionStrategy.OnPush,
})
export class ColorPicker {
  readonly color = input.required<string>();
  readonly colorChange = output<string>();

  protected h = 0;
  protected s = 1;
  protected v = 1;
  protected a = 1;
  protected hexInput = '';

  private emittedColor = '';

  constructor() {
    effect(() => {
      const color = this.color().toLowerCase();
      if (color === this.emittedColor) return;
      this.readHex(color.slice(1));
      this.hexInput = color.slice(1).toUpperCase();
      this.emittedColor = color;
    });
  }

  protected get panelBackground(): string {
    return `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent), hsl(${this.h} 100% 50%)`;
  }

  protected get rgbOpaque(): string {
    return `rgb(${this.rgb().join(' ')})`;
  }

  protected onHexInputChange(raw: string | null): void {
    this.hexInput = (raw ?? '').replace(/[^0-9a-f]/gi, '').slice(0, 8).toUpperCase();
    if (/^(?:[0-9A-F]{6}|[0-9A-F]{8})$/.test(this.hexInput)) {
      this.readHex(this.hexInput);
      this.emitColor();
    }
  }

  protected restoreHex(): void {
    this.hexInput = this.hex().slice(1).toUpperCase();
  }

  protected startPanel(event: PointerEvent): void {
    if (event.button !== 0) return;
    const panel = event.currentTarget as HTMLElement;
    panel.setPointerCapture(event.pointerId);
    this.updatePanel(event);
  }

  protected movePanel(event: PointerEvent): void {
    if ((event.currentTarget as HTMLElement).hasPointerCapture(event.pointerId)) {
      this.updatePanel(event);
    }
  }

  protected movePanelWithKey(event: KeyboardEvent): void {
    switch (event.key) {
      case 'ArrowLeft': this.s = clamp(this.s - 0.01); break;
      case 'ArrowRight': this.s = clamp(this.s + 0.01); break;
      case 'ArrowDown': this.v = clamp(this.v - 0.01); break;
      case 'ArrowUp': this.v = clamp(this.v + 0.01); break;
      default: return;
    }
    event.preventDefault();
    this.emitColorAndRestoreHex();
  }

  protected changeHue(value: string): void {
    this.h = Number(value);
    this.emitColorAndRestoreHex();
  }

  protected changeAlpha(value: string): void {
    this.a = Number(value) / 255;
    this.emitColorAndRestoreHex();
  }

  private updatePanel(event: PointerEvent): void {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    this.s = clamp((event.clientX - rect.left) / rect.width);
    this.v = 1 - clamp((event.clientY - rect.top) / rect.height);
    this.emitColorAndRestoreHex();
  }

  private emitColorAndRestoreHex(): void {
    this.restoreHex();
    this.emitColor();
  }

  private emitColor(): void {
    const color = this.hex();
    if (color === this.color().toLowerCase()) return;
    this.emittedColor = color;
    this.colorChange.emit(color);
  }

  private hex(): string {
    const rgb = this.rgb().map(hexByte).join('');
    const alpha = hexByte(this.a * 255);
    return `#${rgb}${alpha === 'ff' ? '' : alpha}`;
  }

  private readHex(hex: string): void {
    const [r, g, b] = [0, 2, 4].map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255);
    const max = Math.max(r, g, b);
    const delta = max - Math.min(r, g, b);
    if (delta !== 0) {
      const sector = max === r ? (g - b) / delta : max === g ? 2 + (b - r) / delta : 4 + (r - g) / delta;
      this.h = ((sector + 6) % 6) * 60;
    }
    this.s = max ? delta / max : 0;
    this.v = max;
    this.a = hex.length === 8 ? Number.parseInt(hex.slice(6), 16) / 255 : 1;
  }

  private rgb(): number[] {
    const sector = (this.h % 360) / 60;
    const chroma = this.v * this.s;
    const x = chroma * (1 - Math.abs((sector % 2) - 1));
    const offset = this.v - chroma;
    const colors = [[chroma, x, 0], [x, chroma, 0], [0, chroma, x], [0, x, chroma], [x, 0, chroma], [chroma, 0, x]];
    return colors[Math.floor(sector)].map((channel) => Math.round((channel + offset) * 255));
  }
}
