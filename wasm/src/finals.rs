// SPDX-License-Identifier: AGPL-3.0-or-later
use wasm_bindgen::prelude::*;
use wfsim_webapi::final_dispatch;

pub(super) use final_dispatch::{clear, dispatch};

#[wasm_bindgen]
pub fn verify_final(
    generation: u32,
    index: u32,
    replay: &str,
    progress: &js_sys::Function,
) -> String {
    let mut last = u32::MAX;
    final_dispatch::verify(generation, index, replay, &mut |done, total| {
        let pct = done.saturating_mul(100).checked_div(total).unwrap_or(100);
        if last != pct || done == total {
            last = pct;
            let _ = progress.call1(&JsValue::NULL, &JsValue::from(done));
        }
    })
    .unwrap_or_default()
}

#[wasm_bindgen]
pub fn finish_finals(generation: u32, receipts: &str) -> String {
    final_dispatch::finish(generation, receipts).to_string()
}
