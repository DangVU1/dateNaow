// The few Node.js APIs the end-to-end setup uses. `@types/node` is not a
// dependency of this app (tsconfig.e2e.json, like tsconfig.node.json, sets
// `"types": []`), so only these are declared, with the shapes Node 24 has.

declare const process: {
  readonly env: Record<string, string | undefined>;
  readonly platform: string;
};

declare module 'node:child_process' {
  export function execFile(
    file: string,
    args: readonly string[],
    options: {
      cwd?: string;
      env?: Record<string, string | undefined>;
      timeout?: number;
      windowsHide?: boolean;
    },
    callback: (error: Error | null, stdout: string, stderr: string) => void,
  ): unknown;
}

declare module 'node:fs/promises' {
  export function writeFile(
    path: string,
    data: string,
    encoding: 'utf8',
  ): Promise<void>;
}

declare module 'node:url' {
  export function fileURLToPath(url: string | URL): string;
}
