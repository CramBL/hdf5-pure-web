//! Reading dataset and attribute values into a JS-agnostic form.

use crate::compat;
use hdf5_pure::{AttrValue, Dataset, Datatype, DatatypeByteOrder, StringPadding};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Num(f64),
    I64(i64),
    U64(u64),
    Str(String),
    List(Vec<Value>),
}

/// A selection's values: numeric data stays in typed vectors so it can become a JS TypedArray.
#[derive(Debug, PartialEq)]
pub enum Data {
    F32(Vec<f32>),
    F64(Vec<f64>),
    I8(Vec<i8>),
    I16(Vec<i16>),
    I32(Vec<i32>),
    I64(Vec<i64>),
    U8(Vec<u8>),
    U16(Vec<u16>),
    U32(Vec<u32>),
    U64(Vec<u64>),
    Values(Vec<Value>),
}

pub fn read(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Data, String> {
    let e = |e: hdf5_pure::Error| e.to_string();
    let dt = ds.datatype().map_err(e)?;
    if let Some(kind) = compat::numeric_kind(&dt) {
        use compat::NumericKind as K;
        return Ok(match kind {
            K::F32 => Data::F32(compat::read_f32(ds, start, count).map_err(e)?),
            K::F64 => Data::F64(compat::read_f64(ds, start, count).map_err(e)?),
            K::I8 => Data::I8(compat::read_i8(ds, start, count).map_err(e)?),
            K::I16 => Data::I16(compat::read_i16(ds, start, count).map_err(e)?),
            K::I32 => Data::I32(compat::read_i32(ds, start, count).map_err(e)?),
            K::I64 => Data::I64(compat::read_i64(ds, start, count).map_err(e)?),
            K::U8 => Data::U8(compat::read_u8(ds, start, count).map_err(e)?),
            K::U16 => Data::U16(compat::read_u16(ds, start, count).map_err(e)?),
            K::U32 => Data::U32(compat::read_u32(ds, start, count).map_err(e)?),
            K::U64 => Data::U64(compat::read_u64(ds, start, count).map_err(e)?),
        });
    }
    if compat::enum_parts(&dt).is_some() {
        return read_enum(ds, &dt, start, count);
    }
    if compat::string_parts(&dt).is_some() || compat::vlen_string_parts(&dt).is_some() {
        return Ok(Data::Values(
            compat::read_strings(ds, start, count)
                .map_err(e)?
                .into_iter()
                .map(Value::Str)
                .collect(),
        ));
    }
    if contains_vlen(&dt) {
        return Err(
            "Reading variable-length data inside this datatype is not supported yet".into(),
        );
    }
    let size = compat::type_size(&dt);
    if size == 0 {
        return Err("Datatype has zero size".into());
    }
    let raw = compat::read_raw(ds, start, count).map_err(e)?;
    Ok(Data::Values(
        raw.chunks_exact(size).map(|b| decode(&dt, b)).collect(),
    ))
}

/// Reads an enumeration through the typed reader of its integer base type.
fn read_enum(ds: &Dataset, dt: &Datatype, start: &[u64], count: &[u64]) -> Result<Data, String> {
    let e = |e: hdf5_pure::Error| e.to_string();
    let Some((Datatype::FixedPoint(base), _)) = compat::enum_parts(dt) else {
        return Err("enumeration without an integer base type".into());
    };
    Ok(match (base.size().get(), base.layout().signed()) {
        (1, true) => Data::I8(compat::read_i8(ds, start, count).map_err(e)?),
        (1, false) => Data::U8(compat::read_u8(ds, start, count).map_err(e)?),
        (2, true) => Data::I16(compat::read_i16(ds, start, count).map_err(e)?),
        (2, false) => Data::U16(compat::read_u16(ds, start, count).map_err(e)?),
        (4, true) => Data::I32(compat::read_i32(ds, start, count).map_err(e)?),
        (4, false) => Data::U32(compat::read_u32(ds, start, count).map_err(e)?),
        (8, true) => Data::I64(compat::read_i64(ds, start, count).map_err(e)?),
        (8, false) => Data::U64(compat::read_u64(ds, start, count).map_err(e)?),
        (size, _) => return Err(format!("unsupported {size}-byte enumeration base type")),
    })
}

/// An attribute's value, and `true` for an array.
pub fn attr_value(v: &AttrValue) -> (Value, bool) {
    use AttrValue as A;
    fn nums<T: Copy + Into<f64>>(xs: &[T]) -> Value {
        Value::List(xs.iter().map(|x| Value::Num((*x).into())).collect())
    }
    fn strs(xs: &[String]) -> Value {
        Value::List(xs.iter().cloned().map(Value::Str).collect())
    }
    match v {
        A::F32(x) => (Value::Num((*x).into()), false),
        A::F64(x) => (Value::Num(*x), false),
        A::I8(x) => (Value::Num((*x).into()), false),
        A::I16(x) => (Value::Num((*x).into()), false),
        A::I32(x) => (Value::Num((*x).into()), false),
        A::U8(x) => (Value::Num((*x).into()), false),
        A::U16(x) => (Value::Num((*x).into()), false),
        A::U32(x) => (Value::Num((*x).into()), false),
        A::I64(x) => (Value::I64(*x), false),
        A::U64(x) => (Value::U64(*x), false),
        A::F32Array(xs) => (nums(xs), true),
        A::F64Array(xs) => (nums(xs), true),
        A::I8Array(xs) => (nums(xs), true),
        A::I16Array(xs) => (nums(xs), true),
        A::I32Array(xs) => (nums(xs), true),
        A::U8Array(xs) => (nums(xs), true),
        A::U16Array(xs) => (nums(xs), true),
        A::U32Array(xs) => (nums(xs), true),
        A::I64Array(xs) => (
            Value::List(xs.iter().map(|x| Value::I64(*x)).collect()),
            true,
        ),
        A::U64Array(xs) => (
            Value::List(xs.iter().map(|x| Value::U64(*x)).collect()),
            true,
        ),
        A::String(s) | A::AsciiString(s) | A::VarLenString(s) | A::VarLenAsciiString(s) => {
            (Value::Str(s.clone()), false)
        }
        A::StringSized { value, .. } | A::AsciiStringSized { value, .. } => {
            (Value::Str(value.clone()), false)
        }
        A::StringArray(xs)
        | A::AsciiStringArray(xs)
        | A::VarLenAsciiCharArray(xs)
        | A::VarLenStringArray(xs)
        | A::VarLenAsciiStringArray(xs) => (strs(xs), true),
        A::StringArraySized { values, .. } | A::AsciiStringArraySized { values, .. } => {
            (strs(values), true)
        }
        _ => (Value::Null, false),
    }
}

/// Decode one element of a fixed-size datatype from its raw bytes.
pub fn decode(dt: &Datatype, b: &[u8]) -> Value {
    if let Some((base_type, _)) = compat::enum_parts(dt) {
        return decode(base_type, b);
    }
    if let Some((_, padding, _)) = compat::string_parts(dt) {
        return Value::Str(fixed_string(b, &padding));
    }
    if let Some(members) = compat::compound_members(dt) {
        return Value::List(
            members
                .into_iter()
                .map(|(_, offset, dt)| {
                    let start = offset as usize;
                    b.get(start..start + compat::type_size(dt))
                        .map_or(Value::Null, |s| decode(dt, s))
                })
                .collect(),
        );
    }
    if let Some((base, _)) = compat::array_parts(dt) {
        return match compat::type_size(base) {
            0 => Value::Null,
            n => Value::List(b.chunks_exact(n).map(|c| decode(base, c)).collect()),
        };
    }
    match dt {
        Datatype::FixedPoint(t) => {
            let (Some(raw), signed) = (uint(b, t.byte_order()), t.layout().signed()) else {
                return Value::Null;
            };
            match (b.len(), signed) {
                (8, true) => Value::I64(raw as i64),
                (8, false) => Value::U64(raw),
                (_, true) => Value::Num(sign_extend(raw, b.len()) as f64),
                (_, false) => Value::Num(raw as f64),
            }
        }
        Datatype::FloatingPoint(t) => float(b, t.byte_order()).map_or(Value::Null, Value::Num),
        Datatype::Complex(c) => {
            let n = c.component().size().get() as usize;
            let order = c.component().byte_order();
            match (b.get(..n), b.get(n..2 * n)) {
                (Some(re), Some(im)) => Value::List(vec![
                    float(re, order).map_or(Value::Null, Value::Num),
                    float(im, order).map_or(Value::Null, Value::Num),
                ]),
                _ => Value::Null,
            }
        }
        _ => Value::Null,
    }
}

/// Decode an integer of a fixed-point datatype, e.g. an enum member's value.
pub fn decode_int(dt: &Datatype, b: &[u8]) -> Option<i64> {
    let Datatype::FixedPoint(t) = dt else {
        return None;
    };
    let raw = uint(b, t.byte_order())?;
    Some(if t.layout().signed() {
        sign_extend(raw, b.len())
    } else {
        i64::try_from(raw).ok()?
    })
}

fn contains_vlen(dt: &Datatype) -> bool {
    if let Some(members) = compat::compound_members(dt) {
        return members.into_iter().any(|(_, _, dt)| contains_vlen(dt));
    }
    if let Some((base, _)) = compat::array_parts(dt) {
        return contains_vlen(base);
    }
    matches!(dt, Datatype::VariableLength(_))
}

fn uint(b: &[u8], order: DatatypeByteOrder) -> Option<u64> {
    if b.is_empty() || b.len() > 8 {
        return None;
    }
    let fold = |acc: u64, byte: &u8| (acc << 8) | u64::from(*byte);
    Some(match order {
        DatatypeByteOrder::BigEndian => b.iter().fold(0, fold),
        _ => b.iter().rev().fold(0, fold),
    })
}

fn sign_extend(raw: u64, len: usize) -> i64 {
    let shift = 64 - 8 * len as u32;
    ((raw << shift) as i64) >> shift
}

fn float(b: &[u8], order: DatatypeByteOrder) -> Option<f64> {
    let bits = uint(b, order)?;
    Some(match b.len() {
        2 => f16_to_f64(bits as u16),
        4 => f32::from_bits(bits as u32).into(),
        8 => f64::from_bits(bits),
        _ => return None,
    })
}

fn f16_to_f64(h: u16) -> f64 {
    let sign = if h & 0x8000 == 0 { 1.0 } else { -1.0 };
    let exp = i32::from((h >> 10) & 0x1f);
    let frac = f64::from(h & 0x3ff);
    sign * match exp {
        0 => frac * 2f64.powi(-24),
        31 if frac == 0.0 => f64::INFINITY,
        31 => f64::NAN,
        _ => (1.0 + frac / 1024.0) * 2f64.powi(exp - 15),
    }
}

fn fixed_string(b: &[u8], padding: &StringPadding) -> String {
    let b = match padding {
        StringPadding::SpacePad => b.trim_ascii_end(),
        StringPadding::NullPad => {
            let end = b.iter().rposition(|&c| c != 0).map_or(0, |i| i + 1);
            &b[..end]
        }
        _ => b.split(|&c| c == 0).next().unwrap_or_default(),
    };
    String::from_utf8_lossy(b).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_honour_byte_order_and_sign() {
        let le = DatatypeByteOrder::LittleEndian;
        let be = DatatypeByteOrder::BigEndian;
        assert_eq!(uint(&[0x01, 0x02], le), Some(0x0201));
        assert_eq!(uint(&[0x01, 0x02], be), Some(0x0102));
        assert_eq!(sign_extend(0xff, 1), -1);
        assert_eq!(sign_extend(0x7fff, 2), 0x7fff);
        assert_eq!(uint(&[0; 9], le), None);
    }

    #[test]
    fn floats_of_every_width() {
        let le = DatatypeByteOrder::LittleEndian;
        assert_eq!(float(&1.5f32.to_le_bytes(), le), Some(1.5));
        assert_eq!(
            float(&(-2.25f64).to_be_bytes(), DatatypeByteOrder::BigEndian),
            Some(-2.25)
        );
        assert_eq!(float(&0x3c00u16.to_le_bytes(), le), Some(1.0));
        assert_eq!(float(&0xc000u16.to_le_bytes(), le), Some(-2.0));
        assert!(float(&0x7e00u16.to_le_bytes(), le).unwrap().is_nan());
    }

    #[test]
    fn fixed_strings_trim_by_padding() {
        assert_eq!(fixed_string(b"ab\0cd", &StringPadding::NullTerminate), "ab");
        assert_eq!(fixed_string(b"ab\0\0", &StringPadding::NullPad), "ab");
        assert_eq!(fixed_string(b"ab  ", &StringPadding::SpacePad), "ab");
    }
}
