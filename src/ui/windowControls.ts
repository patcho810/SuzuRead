export interface WindowControlTarget {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  isMaximized(): Promise<boolean>;
  close(): Promise<void>;
}

export function createWindowControls(target: WindowControlTarget) {
  return {
    minimize: () => target.minimize(),
    close: () => target.close(),
    isMaximized: () => target.isMaximized(),
    async toggleMaximize() {
      await target.toggleMaximize();
      return target.isMaximized();
    },
  };
}
