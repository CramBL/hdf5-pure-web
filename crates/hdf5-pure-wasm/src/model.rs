//! Entity metadata in the shape `@h5web/app` expects, ready for `serde-wasm-bindgen`.
//!
//! Compound fields and enum mappings go out as `[key, value]` pairs: the worker turns them into a `Map` and an object.

use hdf5_pure::{
    CharacterSet, Datatype, DatatypeByteOrder, FilterId, StringPadding, VariableLengthType,
};
use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind")]
pub enum Entity {
    #[serde(rename = "group")]
    Group {
        name: String,
        path: String,
        attributes: Vec<Attribute>,
        #[serde(skip_serializing_if = "Option::is_none")]
        children: Option<Vec<Entity>>,
    },
    #[serde(rename = "dataset")]
    Dataset {
        name: String,
        path: String,
        attributes: Vec<Attribute>,
        shape: Shape,
        #[serde(rename = "type")]
        dtype: DType,
        #[serde(skip_serializing_if = "Option::is_none")]
        chunks: Option<Vec<u64>>,
        filters: Vec<Filter>,
    },
    #[serde(rename = "datatype")]
    Datatype {
        name: String,
        path: String,
        attributes: Vec<Attribute>,
        #[serde(rename = "type")]
        dtype: DType,
    },
    #[serde(rename = "unresolved")]
    Unresolved {
        name: String,
        path: String,
        attributes: Vec<Attribute>,
    },
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Attribute {
    pub name: String,
    pub shape: Shape,
    #[serde(rename = "type")]
    pub dtype: DType,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Filter {
    pub id: u16,
    pub name: String,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "class")]
pub enum Shape {
    Array { dims: Vec<u64> },
    Scalar { dims: [u64; 0] },
}

impl Shape {
    pub fn from_dims(dims: Vec<u64>) -> Self {
        if dims.is_empty() {
            Shape::Scalar { dims: [] }
        } else {
            Shape::Array { dims }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "class")]
pub enum DType {
    #[serde(rename = "Integer")]
    Integer {
        signed: bool,
        size: u32,
        endianness: Option<&'static str>,
    },
    #[serde(rename = "Float")]
    Float {
        size: u32,
        endianness: Option<&'static str>,
    },
    #[serde(rename = "Complex", rename_all = "camelCase")]
    Complex {
        real_type: Box<DType>,
        imag_type: Box<DType>,
    },
    #[serde(rename = "String", rename_all = "camelCase")]
    String {
        char_set: &'static str,
        str_pad: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        length: Option<u32>,
    },
    #[serde(rename = "Compound")]
    Compound { fields: Vec<(String, DType)> },
    #[serde(rename = "Array")]
    Array { base: Box<DType>, dims: Vec<u32> },
    #[serde(rename = "Array (variable length)")]
    VLen { base: Box<DType> },
    #[serde(rename = "Boolean")]
    Bool { base: Box<DType> },
    #[serde(rename = "Enumeration")]
    Enum {
        base: Box<DType>,
        mapping: Vec<(i64, String)>,
    },
    #[serde(rename = "Time")]
    Time,
    #[serde(rename = "Bitfield")]
    Bitfield { endianness: Option<&'static str> },
    #[serde(rename = "Opaque")]
    Opaque { tag: String },
    #[serde(rename = "Reference")]
    Reference,
    #[serde(rename = "Unknown")]
    Unknown,
}

pub fn dtype_of(dt: &Datatype) -> DType {
    match dt {
        Datatype::Enumeration(e) => {
            let base_type = e.base_type();
            let mapping: Vec<(i64, String)> = e
                .members()
                .iter()
                .filter_map(|m| {
                    let value = crate::values::decode_int(base_type, m.value())?;
                    Some((
                        value,
                        String::from_utf8_lossy(m.name().as_bytes()).into_owned(),
                    ))
                })
                .collect();
            let base = Box::new(dtype_of(base_type));
            if is_bool_mapping(&mapping) {
                DType::Bool { base }
            } else {
                DType::Enum { base, mapping }
            }
        }
        Datatype::String(s) => DType::String {
            char_set: char_set(&s.charset()),
            str_pad: str_pad(&s.padding()),
            length: Some(s.size().get()),
        },
        Datatype::VariableLength(VariableLengthType::String(s)) => DType::String {
            char_set: char_set(&s.charset()),
            str_pad: str_pad(&s.padding()),
            length: None,
        },
        Datatype::VariableLength(VariableLengthType::Sequence(s)) => DType::VLen {
            base: Box::new(dtype_of(s.element_type())),
        },
        Datatype::Compound(c) => {
            let fields: Vec<(String, DType)> = c
                .members()
                .iter()
                .map(|m| {
                    (
                        String::from_utf8_lossy(m.name().as_bytes()).into_owned(),
                        dtype_of(m.datatype()),
                    )
                })
                .collect();
            complex_from_fields(&fields).unwrap_or(DType::Compound { fields })
        }
        Datatype::Array(a) => DType::Array {
            base: Box::new(dtype_of(a.base_type())),
            dims: a.dimensions().to_vec(),
        },
        Datatype::Opaque(o) => DType::Opaque {
            tag: String::from_utf8_lossy(o.tag())
                .trim_end_matches('\0')
                .to_string(),
        },
        Datatype::FixedPoint(t) => DType::Integer {
            signed: t.layout().signed(),
            size: t.size().get() * 8,
            endianness: endianness(t.byte_order()),
        },
        Datatype::FloatingPoint(t) => DType::Float {
            size: t.size().get() * 8,
            endianness: endianness(t.byte_order()),
        },
        Datatype::Complex(c) => {
            let part = dtype_of(&Datatype::FloatingPoint(c.component()));
            DType::Complex {
                real_type: Box::new(part.clone()),
                imag_type: Box::new(part),
            }
        }
        Datatype::Time(_) => DType::Time,
        Datatype::BitField(t) => DType::Bitfield {
            endianness: endianness(t.byte_order()),
        },
        Datatype::Reference { .. } => DType::Reference,
        _ => DType::Unknown,
    }
}

/// h5py (`r`, `i`) and MATLAB (`real`, `imag`) store complex numbers as a two-float compound.
fn complex_from_fields(fields: &[(String, DType)]) -> Option<DType> {
    let [(re_name, re), (im_name, im)] = fields else {
        return None;
    };
    let named = matches!(
        (re_name.as_str(), im_name.as_str()),
        ("r", "i") | ("real", "imag")
    );
    if !named || re != im || !matches!(re, DType::Float { .. }) {
        return None;
    }
    Some(DType::Complex {
        real_type: Box::new(re.clone()),
        imag_type: Box::new(im.clone()),
    })
}

/// h5py stores `bool` as an enum with exactly `FALSE = 0` and `TRUE = 1`.
fn is_bool_mapping(mapping: &[(i64, String)]) -> bool {
    let mut sorted: Vec<_> = mapping.iter().map(|(v, n)| (*v, n.as_str())).collect();
    sorted.sort_unstable();
    sorted == [(0, "FALSE"), (1, "TRUE")]
}

pub fn filter_of(id: FilterId, recorded_name: Option<&str>) -> Filter {
    let name = match id {
        FilterId::Deflate => "Deflate",
        FilterId::Shuffle => "Shuffle",
        FilterId::Fletcher32 => "Fletcher32",
        FilterId::Szip => "SZIP",
        FilterId::Nbit => "N-Bit",
        FilterId::ScaleOffset => "Scale-Offset",
        FilterId::Lzf => "LZF",
        FilterId::Zfp => "ZFP",
        _ => recorded_name.unwrap_or("Unknown"),
    };
    Filter {
        id: id.get(),
        name: name.to_string(),
    }
}

fn endianness(order: DatatypeByteOrder) -> Option<&'static str> {
    match order {
        DatatypeByteOrder::LittleEndian => Some("little-endian"),
        DatatypeByteOrder::BigEndian => Some("big-endian"),
        DatatypeByteOrder::Vax => Some("VAX"),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

fn char_set(cs: &CharacterSet) -> &'static str {
    match cs {
        CharacterSet::Utf8 => "UTF-8",
        _ => "ASCII",
    }
}

fn str_pad(pad: &StringPadding) -> &'static str {
    match pad {
        StringPadding::NullPad => "null-padded",
        StringPadding::SpacePad => "space-padded",
        _ => "null-terminated",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_mapping_matches_h5py_convention_only() {
        assert!(is_bool_mapping(&[(1, "TRUE".into()), (0, "FALSE".into())]));
        assert!(!is_bool_mapping(&[(0, "FALSE".into()), (2, "TRUE".into())]));
        assert!(!is_bool_mapping(&[(0, "OFF".into()), (1, "ON".into())]));
    }

    #[test]
    fn scalar_shape_from_empty_dims() {
        assert_eq!(Shape::from_dims(vec![]), Shape::Scalar { dims: [] });
        assert_eq!(
            Shape::from_dims(vec![2, 3]),
            Shape::Array { dims: vec![2, 3] }
        );
    }
}
