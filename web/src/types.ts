export interface Meta {
  title: string;
  source: string;
  unit: string;
  ref_rms: number;
  fs_hz: number;
  nfft: number;
  rpm_min: number;
  rpm_max: number;
}

export interface RpmSlice {
  rpm: number;
  third_l_db: number[];
  third_a_db: number[];
  octave_l_db: number[];
  octave_a_db: number[];
  overall_l_db: number;
  overall_a_db: number;
}

export interface Dataset {
  meta: Meta;
  rpms: Float32Array;
  freqs: Float32Array;
  db: Float32Array;
  nRpm: number;
  nFreq: number;
  thirdCenters: Float32Array;
  octaveCenters: Float32Array;
  thirdLabels: string[];
  octaveLabels: string[];
  dbMin: number;
  dbMax: number;
}
