export type ChatBind = { key: number; message: string };

export type NativeSettings = {
  kind: 'Cross' | 'Dot';
  color: [number, number, number, number];
  size: number;
  gap: number;
  line_width: number;
  outline: boolean;
  outline_color: [number, number, number, number];
  outline_width: number;
  enabled: boolean;
  hide_on_right_click: boolean;
  chat_binds: ChatBind[];
  t_shape: boolean;
  center_dot: boolean;
  center_dot_size: number;
  rotation_degrees: number;
  clicker_key: number;
  clicker_trigger: number;
  window_title: string | null;
};

export type EngineState = {
  settings: NativeSettings;
  windows: { id: string; name: string }[];
  target: string | null;
};

type EngineRequest =
  | { action: 'state' }
  | { action: 'settings'; patch: Partial<NativeSettings> }
  | { action: 'target'; id: string | null };

export class EngineBridge {
  private readonly core = (
    window as Window & {
      __TAURI__?: { core: { invoke<T>(command: string, args: object): Promise<T> } };
    }
  ).__TAURI__?.core;
  private queue = Promise.resolve();

  readonly available = Boolean(this.core);

  checkUpdate(): Promise<string | null> {
    return this.core?.invoke<string | null>('check_update', {}) ?? Promise.resolve(null);
  }

  installUpdate(version: string): Promise<void> {
    const result = this.queue.then(() => {
      if (!this.core) throw new Error('Настольный режим недоступен');
      return this.core.invoke<void>('install_update', { version });
    });
    this.queue = result.then(
      () => undefined,
      () => undefined,
    );
    return result;
  }

  request(request: EngineRequest): Promise<EngineState> {
    const result = this.queue.then(() => {
      if (!this.core) throw new Error('Настольный режим недоступен');
      return this.core.invoke<EngineState>('engine_request', { request });
    });
    this.queue = result.then(
      () => undefined,
      () => undefined,
    );
    return result;
  }
}
