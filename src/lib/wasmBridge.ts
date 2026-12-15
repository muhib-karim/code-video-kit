/**
 * Transparent bridge to the optional fat-LTO Rust/WASM acceleration crate (`rust/cvk-wasm`).
 *
 * - Set `CVK_DISABLE_WASM=1` (or `true`) to force the 100%-parity pure-TypeScript backend.
 * - If the compiled WASM package (`rust/cvk-wasm/pkg/cvk_wasm.js`) is not present (for
 *   instance in a fresh checkout or browser without pre-initialization), all helpers
 *   silently and identically fall back to TypeScript.
 */

export interface CvkWasmExports {
  cvk_wasm_version(): string;
  encode_qr_wasm(text: string, ecl: number): Uint8Array;
  encode_qr_svg_path_wasm(text: string, ecl: number, quiet: number): string;
  tokenize_wasm(code: string, lang: number): Uint32Array;
  parse_line_ranges_wasm(spec: string): Uint32Array;
  diff_lines_wasm(before: string, after: string): Uint32Array;
  scale_points_wasm(values: Float64Array, width: number, height: number, min: number, max: number): Float64Array;
  path_length_wasm(xy: Float64Array): number;
  build_line_path_wasm(xy: Float64Array): string;
  ranks_for_wasm(values: Float64Array): Uint32Array;
  race_positions_flat_wasm(
    flatValues: Float64Array,
    offsets: Uint32Array,
    lengths: Uint32Array,
    t: number,
    swapP: number,
  ): Float64Array;
  race_positions_batch_wasm(
    flatValues: Float64Array,
    offsets: Uint32Array,
    lengths: Uint32Array,
    times: Float64Array,
    swapPs: Float64Array,
  ): Float64Array;
}

export type AccelBackend = 'rust-wasm' | 'typescript';

interface NodeProcessLike {
  env?: Record<string, string | undefined>;
  versions?: { node?: string };
  cwd?: () => string;
  getBuiltinModule?: (id: string) => unknown;
}

interface NodeModuleBuiltin {
  createRequire: (filename: string) => (id: string) => unknown;
}

interface NodeFsBuiltin {
  existsSync: (p: string) => boolean;
}

interface NodePathBuiltin {
  dirname: (p: string) => string;
  resolve: (...paths: string[]) => string;
}

interface NodeUrlBuiltin {
  fileURLToPath: (url: string) => string;
}

let cachedMod: CvkWasmExports | null | undefined = undefined;
let forcedDisabled: boolean | null = null;

function getNodeProcess(): NodeProcessLike | undefined {
  const g = globalThis as { process?: NodeProcessLike };
  return g.process;
}

function isEnvDisabled(): boolean {
  if (forcedDisabled !== null) return forcedDisabled;
  const proc = getNodeProcess();
  const v = proc?.env?.CVK_DISABLE_WASM;
  return v === '1' || v === 'true';
}

function isValidExports(obj: unknown): obj is CvkWasmExports {
  if (typeof obj !== 'object' || obj === null) return false;
  const rec = obj as Record<string, unknown>;
  return (
    typeof rec.encode_qr_wasm === 'function' &&
    typeof rec.encode_qr_svg_path_wasm === 'function' &&
    typeof rec.tokenize_wasm === 'function' &&
    typeof rec.parse_line_ranges_wasm === 'function' &&
    typeof rec.diff_lines_wasm === 'function' &&
    typeof rec.build_line_path_wasm === 'function' &&
    typeof rec.ranks_for_wasm === 'function' &&
    typeof rec.race_positions_batch_wasm === 'function'
  );
}

function tryLoadSync(): CvkWasmExports | null {
  if (isEnvDisabled()) return null;
  const proc = getNodeProcess();
  if (!proc?.versions?.node || typeof proc.getBuiltinModule !== 'function') {
    return null;
  }
  try {
    const modBuiltin = proc.getBuiltinModule('node:module') as NodeModuleBuiltin | undefined;
    const fsBuiltin = proc.getBuiltinModule('node:fs') as NodeFsBuiltin | undefined;
    const pathBuiltin = proc.getBuiltinModule('node:path') as NodePathBuiltin | undefined;
    const urlBuiltin = proc.getBuiltinModule('node:url') as NodeUrlBuiltin | undefined;
    if (!modBuiltin || !fsBuiltin || !pathBuiltin || !urlBuiltin) return null;

    const here = pathBuiltin.dirname(urlBuiltin.fileURLToPath(import.meta.url));
    const candidates = [
      pathBuiltin.resolve(here, '../../rust/cvk-wasm/pkg/cvk_wasm.js'),
      pathBuiltin.resolve(here, '../rust/cvk-wasm/pkg/cvk_wasm.js'),
    ];
    if (typeof proc.cwd === 'function') {
      candidates.push(pathBuiltin.resolve(proc.cwd(), 'rust/cvk-wasm/pkg/cvk_wasm.js'));
    }

    const req = modBuiltin.createRequire(import.meta.url);
    for (const candidate of candidates) {
      if (fsBuiltin.existsSync(candidate)) {
        const loaded = req(candidate);
        if (isValidExports(loaded)) return loaded;
      }
    }
  } catch {
    return null;
  }
  return null;
}

export function getWasm(): CvkWasmExports | null {
  if (cachedMod === undefined) {
    cachedMod = tryLoadSync();
  }
  return cachedMod;
}

export function isWasmActive(): boolean {
  return getWasm() !== null;
}

export function getAccelBackend(): AccelBackend {
  return isWasmActive() ? 'rust-wasm' : 'typescript';
}

export function refreshAccelBackend(forceDisable?: boolean): AccelBackend {
  forcedDisabled = forceDisable === undefined ? null : forceDisable;
  cachedMod = tryLoadSync();
  return cachedMod ? 'rust-wasm' : 'typescript';
}

export async function initWasm(): Promise<boolean> {
  return getWasm() !== null;
}
