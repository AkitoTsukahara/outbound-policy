//! Network-free bindings. Only sanitized errors cross the JS boundary.
#![forbid(unsafe_code)]
use outbound_policy_core::{CompiledPolicy, Policy, offline::Observation};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn core_version() -> String {
    outbound_policy_core::VERSION.into()
}

#[wasm_bindgen]
pub struct Evaluator(CompiledPolicy);

#[wasm_bindgen]
impl Evaluator {
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str) -> Result<Self, JsError> {
        Policy::parse_schema(config)
            .and_then(Policy::compile)
            .map(Self)
            .map_err(|_| JsError::new("config_invalid"))
    }

    pub fn evaluate(&self, input: &str) -> Result<String, JsError> {
        let request: Observation =
            serde_json::from_str(input).map_err(|_| JsError::new("invalid_observation"))?;
        serde_json::to_string(&request.evaluate(&self.0))
            .map_err(|_| JsError::new("serialization_failed"))
    }
}
