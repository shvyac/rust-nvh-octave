use nvh_core::analysis::SweepSpectra;
use nvh_core::import::load_any;
use nvh_core::synth::DemoKind;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub struct NvhSession {
    spec: Option<SweepSpectra>,
}

#[wasm_bindgen]
impl NvhSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> NvhSession {
        NvhSession { spec: None }
    }

    pub fn load_demo(&mut self, id: &str) -> Result<(), JsValue> {
        let kind = DemoKind::parse(id).ok_or_else(|| JsValue::from_str("unknown demo id"))?;
        self.spec = Some(SweepSpectra::from_demo(kind));
        Ok(())
    }

    pub fn load_text(&mut self, name: &str, text: &str) -> Result<(), JsValue> {
        let spec = load_any(name, text).map_err(|e| JsValue::from_str(&e.0))?;
        self.spec = Some(spec);
        Ok(())
    }

    fn spec(&self) -> Result<&SweepSpectra, JsValue> {
        self.spec
            .as_ref()
            .ok_or_else(|| JsValue::from_str("no dataset loaded"))
    }

    pub fn meta_json(&self) -> Result<String, JsValue> {
        let s = self.spec()?;
        serde_json::to_string(&s.meta).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn rpm_count(&self) -> Result<usize, JsValue> {
        Ok(self.spec()?.n_rpm())
    }

    pub fn freq_count(&self) -> Result<usize, JsValue> {
        Ok(self.spec()?.n_freq())
    }

    pub fn rpms(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self.spec()?.rpm.iter().map(|&v| v as f32).collect())
    }

    pub fn freqs(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self.spec()?.freq_hz.iter().map(|&v| v as f32).collect())
    }

    pub fn colormap_db(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self.spec()?.colormap_db())
    }

    pub fn third_centers(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .spec()?
            .third
            .iter()
            .map(|b| b.nominal_hz as f32)
            .collect())
    }

    pub fn octave_centers(&self) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .spec()?
            .octave
            .iter()
            .map(|b| b.nominal_hz as f32)
            .collect())
    }

    pub fn third_labels(&self) -> Result<String, JsValue> {
        let labels: Vec<&str> = self.spec()?.third.iter().map(|b| b.label.as_str()).collect();
        serde_json::to_string(&labels).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn octave_labels(&self) -> Result<String, JsValue> {
        let labels: Vec<&str> = self.spec()?.octave.iter().map(|b| b.label.as_str()).collect();
        serde_json::to_string(&labels).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn slice_json(&self, rpm: f32) -> Result<String, JsValue> {
        let slice = self.spec()?.slice_at_rpm(rpm as f64);
        serde_json::to_string(&slice).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn band_sum_vs_rpm(&self, mask: &[u8], third: bool, a_weighted: bool) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .spec()?
            .band_sum_vs_rpm(mask, third, a_weighted)
            .into_iter()
            .map(|v| v as f32)
            .collect())
    }

    pub fn overall_vs_rpm(&self, a_weighted: bool) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .spec()?
            .overall_vs_rpm(a_weighted)
            .into_iter()
            .map(|v| v as f32)
            .collect())
    }

    pub fn order_cut(&self, order: f32) -> Result<Vec<f32>, JsValue> {
        Ok(self
            .spec()?
            .order_cut_db(order as f64)
            .into_iter()
            .map(|v| v as f32)
            .collect())
    }

    pub fn export_third_csv(&self, rpm: f32) -> Result<String, JsValue> {
        Ok(self.spec()?.export_third_csv(rpm as f64))
    }

    pub fn export_band_sum_csv(&self, mask: &[u8], third: bool) -> Result<String, JsValue> {
        Ok(self.spec()?.export_band_sum_csv(mask, third))
    }

    pub fn db_min(&self) -> Result<f32, JsValue> {
        Ok(self.spec()?.db_range().0 as f32)
    }

    pub fn db_max(&self) -> Result<f32, JsValue> {
        Ok(self.spec()?.db_range().1 as f32)
    }
}

impl Default for NvhSession {
    fn default() -> Self {
        Self::new()
    }
}
