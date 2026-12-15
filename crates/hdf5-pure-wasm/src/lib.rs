//! WASM bridge between `hdf5-pure` and the H5Web data provider running in a Web Worker.

#[cfg(feature = "next")]
extern crate hdf5_pure_next as hdf5_pure;

mod compat;
mod model;
mod reader;
mod slice;
mod source;
mod values;

use hdf5_pure::{FileAccessProperties, MetadataCacheConfig};
use js_sys::{Array, BigInt, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::Blob;

use values::{Data, Value};

const METADATA_CACHE_BYTES: usize = 16 * 1024 * 1024;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub struct Hdf5Session {
    file: hdf5_pure::File,
}

#[wasm_bindgen]
impl Hdf5Session {
    #[wasm_bindgen(constructor)]
    pub fn new(blob: Blob) -> Result<Hdf5Session, JsError> {
        let source = source::BlobSource::new(blob).map_err(|e| JsError::new(&e))?;
        let options = FileAccessProperties::new()
            .with_metadata_cache(MetadataCacheConfig::new(METADATA_CACHE_BYTES));
        let file = hdf5_pure::File::from_source_with_options(source, options)?;
        Ok(Self { file })
    }

    pub fn entity(&self, path: &str) -> Result<JsValue, JsError> {
        let entity = reader::entity(&self.file, path).map_err(|e| JsError::new(&e))?;
        Ok(serde_wasm_bindgen::to_value(&entity)?)
    }

    #[wasm_bindgen(js_name = attrValues)]
    pub fn attr_values(&self, path: &str) -> Result<JsValue, JsError> {
        let obj = Object::new();
        for (name, value) in reader::attr_values(&self.file, path).map_err(|e| JsError::new(&e))? {
            Reflect::set(&obj, &name.into(), &to_js(value))
                .map_err(|_| JsError::new("Reflect.set failed"))?;
        }
        Ok(obj.into())
    }

    /// Numeric data comes back as a freshly allocated TypedArray, never a view into WASM
    /// memory, so the worker can transfer its buffer.
    pub fn value(&self, path: &str, selection: Option<String>) -> Result<JsValue, JsError> {
        let (data, scalar) =
            reader::value(&self.file, path, selection.as_deref()).map_err(|e| JsError::new(&e))?;
        Ok(data_to_js(data, scalar))
    }

    #[wasm_bindgen(js_name = searchablePaths)]
    pub fn searchable_paths(&self, path: &str) -> Result<Vec<String>, JsError> {
        reader::searchable_paths(&self.file, path).map_err(|e| JsError::new(&e))
    }
}

fn data_to_js(data: Data, scalar: bool) -> JsValue {
    macro_rules! typed {
        ($v:expr, $arr:ty, $one:expr) => {
            if scalar {
                $v.first().map_or(JsValue::UNDEFINED, $one)
            } else {
                <$arr>::from($v.as_slice()).into()
            }
        };
    }
    match data {
        Data::F32(v) => typed!(v, js_sys::Float32Array, |x| JsValue::from(*x)),
        Data::F64(v) => typed!(v, js_sys::Float64Array, |x| JsValue::from(*x)),
        Data::I8(v) => typed!(v, js_sys::Int8Array, |x| JsValue::from(*x)),
        Data::I16(v) => typed!(v, js_sys::Int16Array, |x| JsValue::from(*x)),
        Data::I32(v) => typed!(v, js_sys::Int32Array, |x| JsValue::from(*x)),
        Data::I64(v) => typed!(v, js_sys::BigInt64Array, |x| BigInt::from(*x).into()),
        Data::U8(v) => typed!(v, js_sys::Uint8Array, |x| JsValue::from(*x)),
        Data::U16(v) => typed!(v, js_sys::Uint16Array, |x| JsValue::from(*x)),
        Data::U32(v) => typed!(v, js_sys::Uint32Array, |x| JsValue::from(*x)),
        Data::U64(v) => typed!(v, js_sys::BigUint64Array, |x| BigInt::from(*x).into()),
        Data::Values(v) if scalar => v.into_iter().next().map_or(JsValue::UNDEFINED, to_js),
        Data::Values(v) => to_js(Value::List(v)),
    }
}

fn to_js(value: Value) -> JsValue {
    match value {
        Value::Null => JsValue::NULL,
        Value::Num(x) => x.into(),
        Value::I64(x) => BigInt::from(x).into(),
        Value::U64(x) => BigInt::from(x).into(),
        Value::Str(s) => s.into(),
        Value::List(xs) => xs.into_iter().map(to_js).collect::<Array>().into(),
    }
}
