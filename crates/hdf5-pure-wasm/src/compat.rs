//! API differences between the newest hdf5-pure release and its `main` branch.
//! The `next` feature selects `main`. Delete the release arm once a release catches up.

use hdf5_pure::Datatype;

/// An enumeration's base integer type and its `(name, raw value)` members.
pub type EnumParts<'a> = (&'a Datatype, Vec<(String, &'a [u8])>);

#[cfg(not(feature = "next"))]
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

#[cfg(feature = "next")]
pub fn enum_parts(dt: &Datatype) -> Option<EnumParts<'_>> {
    let Datatype::Enumeration(e) = dt else {
        return None;
    };
    let members = e
        .members()
        .iter()
        .map(|m| {
            let name = String::from_utf8_lossy(m.name.as_bytes()).into_owned();
            (name, m.value.as_slice())
        })
        .collect();
    Some((e.base_type(), members))
}
