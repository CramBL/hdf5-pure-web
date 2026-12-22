/// Parse an H5Web NumPy-style selection string (e.g. `"0, :, :"` or `"10:50, 2"`)
/// into unit-stride `(start, count)` vectors for `hdf5-pure` region reads.
pub fn parse_selection(
    shape: &[u64],
    selection: Option<&str>,
) -> Result<(Vec<u64>, Vec<u64>), String> {
    let Some(sel) = selection.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok((vec![0; shape.len()], shape.to_vec()));
    };

    if shape.is_empty() {
        return Err(format!(
            "Cannot apply selection '{sel}' to a scalar dataset"
        ));
    }

    let parts: Vec<&str> = sel.split(',').map(str::trim).collect();
    if parts.len() != shape.len() {
        return Err(format!(
            "Selection rank {} does not match dataset rank {}",
            parts.len(),
            shape.len()
        ));
    }

    let mut start = Vec::with_capacity(shape.len());
    let mut count = Vec::with_capacity(shape.len());

    for (part, &dim) in parts.iter().zip(shape.iter()) {
        if *part == ":" {
            start.push(0);
            count.push(dim);
        } else if let Some((a, b)) = part.split_once(':') {
            if b.contains(':') {
                return Err(format!("Strided slices are not yet supported: '{part}'"));
            }
            let s: u64 = if a.is_empty() {
                0
            } else {
                a.parse()
                    .map_err(|e| format!("Invalid slice start '{a}': {e}"))?
            };
            let e: u64 = if b.is_empty() {
                dim
            } else {
                b.parse()
                    .map_err(|e| format!("Invalid slice end '{b}': {e}"))?
            };
            if e < s || e > dim {
                return Err(format!("Slice '{part}' out of bounds for dim {dim}"));
            }
            start.push(s);
            count.push(e - s);
        } else {
            let idx: u64 = part
                .parse()
                .map_err(|e| format!("Invalid index '{part}': {e}"))?;
            if idx >= dim {
                return Err(format!("Index {idx} out of bounds for dim {dim}"));
            }
            start.push(idx);
            count.push(1);
        }
    }

    Ok((start, count))
}

/// Whether a selection indexes every dimension, e.g. `"3"` or `"3, 5"`.
pub fn selects_one_element(selection: &str) -> bool {
    !selection.trim().is_empty() && !selection.contains(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_selection_when_none() {
        assert_eq!(
            parse_selection(&[4, 5], None).unwrap(),
            (vec![0, 0], vec![4, 5])
        );
    }

    #[test]
    fn mixed_index_and_range() {
        assert_eq!(
            parse_selection(&[10, 20, 30], Some("3, 5:15, :")).unwrap(),
            (vec![3, 5, 0], vec![1, 10, 30])
        );
    }

    #[test]
    fn rejects_strided_slice() {
        assert!(parse_selection(&[10], Some("0:10:2")).is_err());
    }

    #[test]
    fn rejects_out_of_bounds() {
        assert!(parse_selection(&[4, 5], Some("4, :")).is_err());
        assert!(parse_selection(&[4], Some("2:5")).is_err());
        assert!(parse_selection(&[4], Some("3:2")).is_err());
    }

    #[test]
    fn scalar_takes_no_selection() {
        assert_eq!(parse_selection(&[], None).unwrap(), (vec![], vec![]));
        assert_eq!(parse_selection(&[], Some("  ")).unwrap(), (vec![], vec![]));
        assert!(parse_selection(&[], Some("0")).is_err());
    }

    #[test]
    fn open_ended_ranges() {
        assert_eq!(
            parse_selection(&[10], Some(":4")).unwrap(),
            (vec![0], vec![4])
        );
        assert_eq!(
            parse_selection(&[10], Some("6:")).unwrap(),
            (vec![6], vec![4])
        );
        assert_eq!(
            parse_selection(&[10], Some(":")).unwrap(),
            (vec![0], vec![10])
        );
    }

    #[test]
    fn rejects_rank_mismatch_and_garbage() {
        assert!(parse_selection(&[4, 5], Some(":")).is_err());
        assert!(parse_selection(&[4], Some("x")).is_err());
        assert!(parse_selection(&[4], Some("-1")).is_err());
    }
}
