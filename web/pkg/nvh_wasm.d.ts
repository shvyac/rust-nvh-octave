/* tslint:disable */
/* eslint-disable */

export class NvhSession {
    free(): void;
    [Symbol.dispose](): void;
    band_sum_vs_rpm(mask: Uint8Array | number[], third: boolean, a_weighted: boolean): Float32Array;
    colormap_db(): Float32Array;
    db_max(): number;
    db_min(): number;
    export_band_sum_csv(mask: Uint8Array | number[], third: boolean): string;
    export_third_csv(rpm: number): string;
    freq_count(): number;
    freqs(): Float32Array;
    load_demo(id: string): void;
    load_text(name: string, text: string): void;
    meta_json(): string;
    constructor();
    octave_centers(): Float32Array;
    octave_labels(): string;
    order_cut(order: number): Float32Array;
    overall_vs_rpm(a_weighted: boolean): Float32Array;
    rpm_count(): number;
    rpms(): Float32Array;
    slice_json(rpm: number): string;
    third_centers(): Float32Array;
    third_labels(): string;
}

export function start(): void;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_nvhsession_free: (a: number, b: number) => void;
    readonly nvhsession_band_sum_vs_rpm: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly nvhsession_colormap_db: (a: number) => [number, number, number, number];
    readonly nvhsession_db_max: (a: number) => [number, number, number];
    readonly nvhsession_db_min: (a: number) => [number, number, number];
    readonly nvhsession_export_band_sum_csv: (a: number, b: number, c: number, d: number) => [number, number, number, number];
    readonly nvhsession_export_third_csv: (a: number, b: number) => [number, number, number, number];
    readonly nvhsession_freq_count: (a: number) => [number, number, number];
    readonly nvhsession_freqs: (a: number) => [number, number, number, number];
    readonly nvhsession_load_demo: (a: number, b: number, c: number) => [number, number];
    readonly nvhsession_load_text: (a: number, b: number, c: number, d: number, e: number) => [number, number];
    readonly nvhsession_meta_json: (a: number) => [number, number, number, number];
    readonly nvhsession_new: () => number;
    readonly nvhsession_octave_centers: (a: number) => [number, number, number, number];
    readonly nvhsession_octave_labels: (a: number) => [number, number, number, number];
    readonly nvhsession_order_cut: (a: number, b: number) => [number, number, number, number];
    readonly nvhsession_overall_vs_rpm: (a: number, b: number) => [number, number, number, number];
    readonly nvhsession_rpm_count: (a: number) => [number, number, number];
    readonly nvhsession_rpms: (a: number) => [number, number, number, number];
    readonly nvhsession_slice_json: (a: number, b: number) => [number, number, number, number];
    readonly nvhsession_third_centers: (a: number) => [number, number, number, number];
    readonly nvhsession_third_labels: (a: number) => [number, number, number, number];
    readonly start: () => void;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
