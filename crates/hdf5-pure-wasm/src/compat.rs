//! API differences between the newest hdf5-pure release and its `main` branch.
//! The `next` feature selects `main`. Delete the release arms once a release catches up.

use hdf5_pure::{CharacterSet, Datatype, Filter, StringPadding};

#[cfg(not(feature = "next"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NumericKind {
    F32,
    F64,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
}

#[cfg(feature = "next")]
pub use hdf5_pure::NumericKind;

/// An enumeration's base integer type and its `(name, raw value)` members.
pub type EnumParts<'a> = (&'a Datatype, Vec<(String, &'a [u8])>);

/// A fixed-length string's size in bytes, padding and character set.
pub type StringParts = (u32, StringPadding, CharacterSet);

/// A compound member's name, byte offset and datatype.
pub type Member<'a> = (String, u64, &'a Datatype);

#[cfg(not(feature = "next"))]
mod imp {

    use hdf5_pure::{Dataset, Error};
    pub fn read_f32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<f32>, Error> {
        ds.read_f32_region(start, count)
    }

    pub fn read_f64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<f64>, Error> {
        ds.read_f64_region(start, count)
    }

    pub fn read_i8(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i8>, Error> {
        ds.read_i8_region(start, count)
    }

    pub fn read_i16(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i16>, Error> {
        ds.read_i16_region(start, count)
    }

    pub fn read_i32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i32>, Error> {
        ds.read_i32_region(start, count)
    }

    pub fn read_i64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i64>, Error> {
        ds.read_i64_region(start, count)
    }

    pub fn read_u8(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u8>, Error> {
        ds.read_u8_region(start, count)
    }

    pub fn read_u16(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u16>, Error> {
        ds.read_u16_region(start, count)
    }

    pub fn read_u32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u32>, Error> {
        ds.read_u32_region(start, count)
    }

    pub fn read_u64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u64>, Error> {
        ds.read_u64_region(start, count)
    }

    pub fn read_strings(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<String>, Error> {
        ds.read_string_region(start, count)
    }

    pub fn read_raw(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u8>, Error> {
        ds.read_raw_region(start, count)
    }
    use super::*;
    use hdf5_pure::VariableLengthType;

    pub fn enum_parts(dt: &Datatype) -> Option<EnumParts<'_>> {
        let Datatype::Enumeration {
            base_type, members, ..
        } = dt
        else {
            return None;
        };
        let members = members
            .iter()
            .map(|m| (m.name.clone(), m.value.as_slice()))
            .collect();
        Some((base_type, members))
    }

    pub fn string_parts(dt: &Datatype) -> Option<StringParts> {
        let Datatype::String {
            size,
            padding,
            charset,
        } = dt
        else {
            return None;
        };
        Some((*size, padding.clone(), charset.clone()))
    }

    pub fn vlen_string_parts(dt: &Datatype) -> Option<(StringPadding, CharacterSet)> {
        let Datatype::VariableLength(VariableLengthType::String(s)) = dt else {
            return None;
        };
        Some((s.padding().clone(), s.charset().clone()))
    }

    pub fn vlen_element(dt: &Datatype) -> Option<&Datatype> {
        let Datatype::VariableLength(VariableLengthType::Sequence { element_type }) = dt else {
            return None;
        };
        Some(element_type)
    }

    pub fn compound_members(dt: &Datatype) -> Option<Vec<Member<'_>>> {
        let Datatype::Compound { members, .. } = dt else {
            return None;
        };
        Some(
            members
                .iter()
                .map(|m| (m.name.clone(), m.byte_offset, &m.datatype))
                .collect(),
        )
    }

    pub fn array_parts(dt: &Datatype) -> Option<(&Datatype, &[u32])> {
        let Datatype::Array {
            base_type,
            dimensions,
        } = dt
        else {
            return None;
        };
        Some((base_type, dimensions))
    }

    pub fn opaque_tag(dt: &Datatype) -> Option<&[u8]> {
        let Datatype::Opaque { tag, .. } = dt else {
            return None;
        };
        Some(tag)
    }

    pub fn type_size(dt: &Datatype) -> usize {
        dt.type_size() as usize
    }

    pub fn numeric_kind(dt: &Datatype) -> Option<NumericKind> {
        match dt {
            Datatype::FloatingPoint(numeric) if numeric.size().get() == 4 => Some(NumericKind::F32),
            Datatype::FloatingPoint(numeric) if numeric.size().get() == 8 => Some(NumericKind::F64),
            Datatype::FixedPoint(numeric) => {
                match (numeric.size().get(), numeric.layout().signed()) {
                    (1, true) => Some(NumericKind::I8),
                    (2, true) => Some(NumericKind::I16),
                    (4, true) => Some(NumericKind::I32),
                    (8, true) => Some(NumericKind::I64),
                    (1, false) => Some(NumericKind::U8),
                    (2, false) => Some(NumericKind::U16),
                    (4, false) => Some(NumericKind::U32),
                    (8, false) => Some(NumericKind::U64),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn filter_recorded_name(filter: &Filter) -> Option<&str> {
        filter.name()
    }
}

#[cfg(feature = "next")]
mod imp {

    use hdf5_pure::{Dataset, Error, Hyperslab};
    pub fn read_f32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<f32>, Error> {
        ds.read_region::<f32>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_f64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<f64>, Error> {
        ds.read_region::<f64>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_i8(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i8>, Error> {
        ds.read_region::<i8>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_i16(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i16>, Error> {
        ds.read_region::<i16>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_i32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i32>, Error> {
        ds.read_region::<i32>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_i64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<i64>, Error> {
        ds.read_region::<i64>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_u8(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u8>, Error> {
        ds.read_region::<u8>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_u16(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u16>, Error> {
        ds.read_region::<u16>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_u32(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u32>, Error> {
        ds.read_region::<u32>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_u64(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u64>, Error> {
        ds.read_region::<u64>(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_strings(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<String>, Error> {
        ds.read_string_region(Hyperslab::starting_at(start).with_count(count))
    }

    pub fn read_raw(ds: &Dataset, start: &[u64], count: &[u64]) -> Result<Vec<u8>, Error> {
        ds.read_raw_region(Hyperslab::starting_at(start).with_count(count))
    }
    use super::*;
    use hdf5_pure::VariableLengthType;

    fn lossy(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    pub fn enum_parts(dt: &Datatype) -> Option<EnumParts<'_>> {
        let Datatype::Enumeration(e) = dt else {
            return None;
        };
        let members = e
            .members()
            .iter()
            .map(|m| (lossy(m.name().as_bytes()), m.value()))
            .collect();
        Some((e.base_type(), members))
    }

    pub fn string_parts(dt: &Datatype) -> Option<StringParts> {
        let Datatype::String(s) = dt else {
            return None;
        };
        Some((s.size().get(), s.padding(), s.charset()))
    }

    pub fn vlen_string_parts(dt: &Datatype) -> Option<(StringPadding, CharacterSet)> {
        let Datatype::VariableLength(VariableLengthType::String(s)) = dt else {
            return None;
        };
        Some((s.padding(), s.charset()))
    }

    pub fn vlen_element(dt: &Datatype) -> Option<&Datatype> {
        let Datatype::VariableLength(VariableLengthType::Sequence(s)) = dt else {
            return None;
        };
        Some(s.element_type())
    }

    pub fn compound_members(dt: &Datatype) -> Option<Vec<Member<'_>>> {
        let Datatype::Compound(c) = dt else {
            return None;
        };
        Some(
            c.members()
                .iter()
                .map(|m| (lossy(m.name().as_bytes()), m.byte_offset(), m.datatype()))
                .collect(),
        )
    }

    pub fn array_parts(dt: &Datatype) -> Option<(&Datatype, &[u32])> {
        let Datatype::Array(a) = dt else {
            return None;
        };
        Some((a.base_type(), a.dimensions()))
    }

    pub fn opaque_tag(dt: &Datatype) -> Option<&[u8]> {
        let Datatype::Opaque(o) = dt else {
            return None;
        };
        Some(o.tag())
    }

    /// Zero for variable-length types, which have no fixed element size.
    pub fn type_size(dt: &Datatype) -> usize {
        dt.fixed_size().map_or(0, |n| n.get() as usize)
    }

    pub fn numeric_kind(dt: &Datatype) -> Option<NumericKind> {
        dt.numeric_kind()
    }

    pub fn filter_recorded_name(filter: &Filter) -> Option<&str> {
        filter.recorded_name()
    }
}

pub use imp::*;
