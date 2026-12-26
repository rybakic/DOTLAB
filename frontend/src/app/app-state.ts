import { computed, Injectable, signal } from '@angular/core';
import type { NgModel } from '@angular/forms';
import { EngineBridge, type ChatBind, type EngineState, type NativeSettings } from './engine';

type Settings = {
  kind: 'cross' | 'dot';
  color: string;
  width: number;
  gap: number;
  size: number;
  outline: boolean;
  outlineColor: string;
  outlineWidth: number;
  tShape: boolean;
  dot: boolean;
  dotDiameter: number;
  rotation: number;
  hideOnRightClick: boolean;
  enabled: boolean;

};

type NumberSetting = 'width' | 'gap' | 'size' | 'outlineWidth' | 'dotDiameter' | 'rotation';

type NumberField = {
  key: NumberSetting;
  label: string;
  min: number;
  max: number;
  step: number;
};

const defaults: Settings = {
  kind: 'cross',
  color: '#00ff50',
  width: 2,
  gap: 4,
  size: 12,
  outline: true,
  outlineColor: '#000000',
  outlineWidth: 2,
  tShape: false,
  dot: false,
  dotDiameter: 2,
  rotation: 0,
  hideOnRightClick: false,
  enabled: true,

};

@Injectable({ providedIn: 'root' })
export class AppState {
  readonly engine = new EngineBridge();
  readonly state = signal<EngineState | null>(null);
  readonly error = signal('');
  readonly updateVersion = signal<string | null>(null);
  readonly updating = signal(false);
  readonly wholeScreen = 'screen';
  readonly windowName = (id: string): string =>
    this.state()?.windows.find((item) => item.id === id)?.name ?? 'Весь экран';

  constructor() {
    if (this.engine.available) void this.refresh();
    void this.engine
      .checkUpdate()
      .then((version) => this.updateVersion.set(version))
      .catch((error: unknown) => console.warn('Проверка обновлений', error));
  }

  async installUpdate(version: string): Promise<void> {
    this.updating.set(true);
    try {
      await this.engine.installUpdate(version);
    } catch (error) {
      this.error.set(String(error));
    } finally {
      this.updating.set(false);
    }
  }

  readonly settings = signal<Settings>({ ...defaults });
  readonly numberFields: readonly NumberField[] = [
    { key: 'width', label: 'Толщина', min: 1, max: 10, step: 0.1 },
    { key: 'size', label: 'Размер', min: 1, max: 40, step: 0.1 },
    { key: 'gap', label: 'Зазор', min: 0, max: 30, step: 0.1 },
    { key: 'rotation', label: 'Поворот, °', min: -180, max: 180, step: 1 },
    { key: 'dotDiameter', label: 'Диаметр точки', min: 1, max: 10, step: 0.1 },
    { key: 'outlineWidth', label: 'Толщина обводки', min: 0, max: 8, step: 0.1 },
  ];

  readonly colorFields = [
    { key: 'color', label: 'Прицел' },
    { key: 'outlineColor', label: 'Обводка' },
  ] as const;

  changeNumber(field: NumberField, value: number | null): void {
    if (value === null || !Number.isFinite(value) || value < field.min || value > field.max) return;
    if (value !== this.settings()[field.key]) this.set(field.key, value);
  }

  finishNumber(field: NumberField, model: NgModel): void {
    const value: number | null = model.value;
    const previous = this.settings()[field.key];
    const next =
      value === null || !Number.isFinite(value)
        ? previous
        : Math.min(field.max, Math.max(field.min, value));
    if (next !== value) model.control.setValue(next, { emitViewToModelChange: false });
    if (next !== previous) this.set(field.key, next);
  }

  readonly arms = computed(() => {
    const { gap, size, tShape } = this.settings();
    const end = gap + size;
    const segments = [`M ${-end} 0 H ${-gap}`, `M ${gap} 0 H ${end}`, `M 0 ${gap} V ${end}`];
    if (!tShape) segments.push(`M 0 ${-end} V ${-gap}`);
    return segments.join(' ');
  });

  readonly layers = computed(() => {
    const settings = this.settings();
    const face = { id: 'face', color: settings.color, border: 0 };
    return settings.outline && settings.outlineWidth > 0
      ? [{ id: 'outline', color: settings.outlineColor, border: settings.outlineWidth }, face]
      : [face];
  });

  set<K extends keyof Settings>(key: K, value: Settings[K]): void {
    this.settings.update((settings) => ({ ...settings, [key]: value }));
    if (!this.engine.available) return;
    const settings = this.settings();
    const mapping: Record<keyof Settings, keyof NativeSettings> = {
      kind: 'kind',
      color: 'color',
      width: 'line_width',
      gap: 'gap',
      size: 'size',
      outline: 'outline',
      outlineColor: 'outline_color',
      outlineWidth: 'outline_width',
      tShape: 't_shape',
      dot: 'center_dot',
      dotDiameter: 'center_dot_size',
      rotation: 'rotation_degrees',
      hideOnRightClick: 'hide_on_right_click',
      enabled: 'enabled',

    };
    const nativeValue =
      key === 'kind'
        ? settings.kind === 'cross'
          ? 'Cross'
          : 'Dot'
        : key === 'color' || key === 'outlineColor'
          ? this.colorBytes(key === 'color' ? settings.color : settings.outlineColor)
          : value;
    void this.engine
      .request({ action: 'settings', patch: { [mapping[key]]: nativeValue } })
      .then((state) => {
        this.state.set(state);
        this.error.set('');
      })
      .catch((error: unknown) => this.error.set(String(error)));
  }

  async refresh(): Promise<void> {
    try {
      const state = await this.engine.request({ action: 'state' });
      const s = state.settings;
      this.settings.set({
        kind: s.kind === 'Cross' ? 'cross' : 'dot',
        color: this.colorHex(s.color),
        width: s.line_width,
        gap: s.gap,
        size: s.size,
        outline: s.outline,
        outlineColor: this.colorHex(s.outline_color),
        outlineWidth: s.outline_width,
        tShape: s.t_shape,
        dot: s.center_dot,
        dotDiameter: s.center_dot_size,
        rotation: s.rotation_degrees,
        hideOnRightClick: s.hide_on_right_click,
        enabled: s.enabled,

      });
      this.state.set(state);
      this.error.set('');
    } catch (error) {
      this.error.set(String(error));
    }
  }

  private colorHex(color: NativeSettings['color']): string {
    return (
      '#' +
      color
        .slice(0, color[3] === 255 ? 3 : 4)
        .map((value) => value.toString(16).padStart(2, '0'))
        .join('')
    );
  }

  private colorBytes(hex: string): number[] {
    return [1, 3, 5, 7].map((i) => Number.parseInt(hex.slice(i, i + 2) || 'ff', 16));
  }

  readonly capturingClickerKey = signal(false);
  readonly capturingClickerTrigger = signal(false);
  captureClickerKey(event: KeyboardEvent): void {
    if ((!this.capturingClickerKey() && !this.capturingClickerTrigger()) || event.repeat) return;
    event.preventDefault();
    if (event.code === 'Escape') { this.capturingClickerKey.set(false); this.capturingClickerTrigger.set(false); return; }
    let vk = this.chatVirtualKeys[event.code];
    if (/^Key[A-Z]$/.test(event.code)) vk = event.code.charCodeAt(3);
    if (/^Digit[0-9]$/.test(event.code)) vk = event.code.charCodeAt(5);
    if (/^Numpad[0-9]$/.test(event.code)) vk = 96 + Number(event.code[6]);
    if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.code)) vk = 111 + Number(event.code.slice(1));
    if (event.code.startsWith('Shift')) vk = 16;
    if (event.code.startsWith('Control')) vk = 17;
    if (event.code.startsWith('Alt')) vk = 18;
    if (!vk) return;
    if (vk === 88) { this.error.set('Клавиша X используется автокликером'); return; }
    this.chooseClickerKey(vk);
  }

  captureClickerMouse(event: PointerEvent): void {
    if ((!this.capturingClickerKey() && !this.capturingClickerTrigger()) || event.button < 0 || event.button > 4) return;
    event.preventDefault();
    this.chooseClickerKey([1, 4, 2, 5, 6][event.button]);
  }

  private chooseClickerKey(vk: number): void {
    const isTrigger = this.capturingClickerTrigger();
    this.capturingClickerKey.set(false);
    this.capturingClickerTrigger.set(false);
    const patch = isTrigger ? { clicker_trigger: vk } : { clicker_key: vk };
    void this.engine.request({ action: 'settings', patch })
      .then((state) => { this.state.set(state); this.error.set(''); })
      .catch((error: unknown) => this.error.set(String(error)));
  }

  readonly capturingChatKey = signal(false);
  readonly draftKey = signal<number | null>(null);
  readonly draftMessage = signal('Я курьер, не стреляйте');
  readonly editingKey = signal<number | null>(null);

  chatKeyName(key: number | null): string {
    if (!key) return 'Назначить клавишу';
    if (key <= 12) return `F${key}`;
    const vk = key - 256;
    if (vk === 1) return 'Левая кнопка мыши';
    if (vk === 2) return 'Правая кнопка мыши';
    if (vk === 4) return 'Средняя кнопка мыши';
    if (vk === 16) return 'Shift';
    if (vk === 17) return 'Ctrl';
    if (vk === 18) return 'Alt';
    if (vk === 5 || vk === 6) return `Мышь ${vk - 1}`;
    if (vk >= 112 && vk <= 135) return `F${vk - 111}`;
    if (vk >= 96 && vk <= 105) return `Num ${vk - 96}`;
    if ((vk >= 48 && vk <= 57) || (vk >= 65 && vk <= 90)) return String.fromCharCode(vk);
    return (
      Object.keys(this.chatVirtualKeys).find((code) => this.chatVirtualKeys[code] === vk) ??
      'Назначить клавишу'
    );
  }

  private readonly chatVirtualKeys: Record<string, number> = {
    Backspace: 8,
    Tab: 9,
    Space: 32,
    PageUp: 33,
    PageDown: 34,
    End: 35,
    Home: 36,
    ArrowLeft: 37,
    ArrowUp: 38,
    ArrowRight: 39,
    ArrowDown: 40,
    Insert: 45,
    Delete: 46,
    NumpadMultiply: 106,
    NumpadAdd: 107,
    NumpadSubtract: 109,
    NumpadDecimal: 110,
    NumpadDivide: 111,
    Semicolon: 186,
    Equal: 187,
    Comma: 188,
    Minus: 189,
    Period: 190,
    Slash: 191,
    Backquote: 192,
    BracketLeft: 219,
    Backslash: 220,
    BracketRight: 221,
    Quote: 222,
  };

  captureChatKey(event: KeyboardEvent): void {
    if (!this.capturingChatKey()) return;
    event.preventDefault();
    if (event.repeat) return;
    const code = event.code;
    if (code === 'Escape') {
      this.capturingChatKey.set(false);
      return;
    }
    let vk = this.chatVirtualKeys[code];
    if (/^Key[A-Z]$/.test(code)) vk = code.charCodeAt(3);
    if (/^Digit[0-9]$/.test(code)) vk = code.charCodeAt(5);
    if (/^Numpad[0-9]$/.test(code)) vk = 96 + Number(code[6]);
    if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) vk = 111 + Number(code.slice(1));
    if (!vk) return;
    this.chooseChatKey(vk);
  }

  captureMouse(event: PointerEvent): void {
    if (!this.capturingChatKey() || (event.button !== 3 && event.button !== 4)) return;
    event.preventDefault();
    this.chooseChatKey(event.button + 2);
  }

  private chooseChatKey(virtualKey: number): void {
    this.draftKey.set(256 + virtualKey);
    this.capturingChatKey.set(false);
  }

  editBind(bind: ChatBind): void {
    this.editingKey.set(bind.key);
    this.draftKey.set(bind.key);
    this.draftMessage.set(bind.message);
  }

  resetBind(): void {
    this.editingKey.set(null);
    this.draftKey.set(null);
    this.draftMessage.set('Я курьер, не стреляйте');
  }

  async saveBind(): Promise<void> {
    const key = this.draftKey();
    const message = this.draftMessage().trim();
    if (!key || !message) return;
    const binds = this.state()?.settings.chat_binds ?? [];
    if (
      await this.setBinds([
        ...binds.filter((bind) => bind.key !== this.editingKey()),
        { key, message },
      ])
    ) {
      this.resetBind();
    }
  }

  async removeBind(key: number): Promise<void> {
    if (
      (await this.setBinds(
        (this.state()?.settings.chat_binds ?? []).filter((bind) => bind.key !== key),
      )) &&
      this.editingKey() === key
    )
      this.resetBind();
  }

  private async setBinds(binds: ChatBind[]): Promise<boolean> {
    try {
      this.state.set(
        await this.engine.request({ action: 'settings', patch: { chat_binds: binds } }),
      );
      this.error.set('');
      return true;
    } catch (error) {
      this.error.set(String(error));
      return false;
    }
  }

  async selectTarget(id: string): Promise<void> {
    try {
      this.state.set(
        await this.engine.request({ action: 'target', id: id === this.wholeScreen ? null : id }),
      );
      this.error.set('');
    } catch (error) {
      this.error.set(String(error));
    }
  }

  visible(key: NumberSetting): boolean {
    const settings = this.settings();
    switch (key) {
      case 'outlineWidth':
        return settings.outline;
      case 'dotDiameter':
        return settings.kind === 'cross' && settings.dot;
      case 'rotation':
      case 'gap':
      case 'size':
        return settings.kind === 'cross';
      default:
        return true;
    }
  }
}
