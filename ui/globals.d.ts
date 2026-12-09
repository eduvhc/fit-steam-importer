// Globals the window gets from Tauri (withGlobalTauri) and the test harness.
interface Window {
  __TAURI__: {
    core: {
      invoke(command: string, args?: Record<string, unknown>): Promise<any>;
      Channel: new <T = unknown>() => { onmessage: (message: T) => void };
    };
    event: { listen(name: string, callback: (event: { payload: any }) => void): Promise<() => void> };
    [plugin: string]: any;
  };
}
