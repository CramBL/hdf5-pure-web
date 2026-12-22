//! Navigation of an open file into H5Web entities, independent of JS.

use hdf5_pure::{AttrValue, Dataset, Datatype, File, Group};

use crate::model::{Attribute, Entity, Shape, dtype_of, filter_of};
use crate::slice::{parse_selection, selects_one_element};
use crate::values::{self, Data, Value};

enum Node {
    Group(Group),
    Dataset(Dataset),
    Datatype(Datatype),
}

pub fn entity(file: &File, path: &str) -> Result<Entity, String> {
    let path = normalize(path);
    let node = resolve(file, &path)?;
    describe(&path, node, true)
}

pub fn attr_values(file: &File, path: &str) -> Result<Vec<(String, Value)>, String> {
    let attrs = match resolve(file, &normalize(path))? {
        Node::Group(g) => g.attrs(),
        Node::Dataset(d) => d.attrs(),
        Node::Datatype(_) => return Ok(Vec::new()),
    }
    .map_err(|e| e.to_string())?;
    let mut out: Vec<_> = attrs
        .iter()
        .map(|(name, v)| (name.clone(), values::attr_value(v).0))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Returns the selected values and whether they are a single element, which H5Web expects unwrapped.
pub fn value(file: &File, path: &str, selection: Option<&str>) -> Result<(Data, bool), String> {
    let Node::Dataset(ds) = resolve(file, &normalize(path))? else {
        return Err(format!("{path} is not a dataset"));
    };
    let shape = ds.shape().map_err(|e| e.to_string())?;
    let (start, count) = parse_selection(&shape, selection)?;
    let is_scalar = shape.is_empty() || selection.is_some_and(selects_one_element);
    Ok((values::read(&ds, &start, &count)?, is_scalar))
}

/// Bounds the search walk: hdf5-pure exposes no object identity, so hard-link cycles
/// can't be detected and would otherwise be walked forever.
const SEARCH_MAX_DEPTH: usize = 32;
const SEARCH_MAX_PATHS: usize = 100_000;

/// Every group and dataset path below `path`, for H5Web's search.
pub fn searchable_paths(file: &File, path: &str) -> Result<Vec<String>, String> {
    let root = normalize(path);
    let Node::Group(group) = resolve(file, &root)? else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    let mut stack = vec![(root, group, 0)];
    while let Some((path, group, depth)) = stack.pop() {
        for name in group.datasets().map_err(|e| e.to_string())? {
            out.push(join(&path, &name));
        }
        for name in group.groups().map_err(|e| e.to_string())? {
            let child = join(&path, &name);
            out.push(child.clone());
            if depth < SEARCH_MAX_DEPTH
                && let Ok(g) = group.group(&name)
            {
                stack.push((child, g, depth + 1));
            }
        }
        if out.len() >= SEARCH_MAX_PATHS {
            out.truncate(SEARCH_MAX_PATHS);
            break;
        }
    }
    out.sort();
    Ok(out)
}

fn resolve(file: &File, path: &str) -> Result<Node, String> {
    let rel = path.trim_matches('/');
    if rel.is_empty() {
        return Ok(Node::Group(file.root()));
    }
    if let Ok(g) = file.group(rel) {
        return Ok(Node::Group(g));
    }
    match file.dataset(rel) {
        Ok(d) => Ok(Node::Dataset(d)),
        Err(err) => file
            .root()
            .named_datatype(rel)
            .map(Node::Datatype)
            .map_err(|_| format!("{path}: {err}")),
    }
}

fn describe(path: &str, node: Node, with_children: bool) -> Result<Entity, String> {
    let e = |e: hdf5_pure::Error| e.to_string();
    let name = leaf_name(path);
    Ok(match node {
        Node::Group(g) => Entity::Group {
            attributes: attributes(g.attr_datatypes(), g.attrs()),
            children: if with_children {
                Some(children(path, &g)?)
            } else {
                None
            },
            name,
            path: path.to_string(),
        },
        // Only shape and type are required: an unreadable attribute or layout surfaces when the data is read.
        Node::Dataset(d) => Entity::Dataset {
            attributes: attributes(d.attr_datatypes(), d.attrs()),
            shape: Shape::from_dims(d.shape().map_err(e)?),
            dtype: dtype_of(&d.datatype().map_err(e)?),
            chunks: d.chunk_shape().ok().flatten(),
            filters: d
                .filter_pipeline()
                .unwrap_or_default()
                .iter()
                .map(|f| filter_of(f.id(), f.recorded_name()))
                .collect(),
            name,
            path: path.to_string(),
        },
        Node::Datatype(dt) => Entity::Datatype {
            name,
            path: path.to_string(),
            attributes: Vec::new(),
            dtype: dtype_of(&dt),
        },
    })
}

fn children(path: &str, group: &Group) -> Result<Vec<Entity>, String> {
    let e = |e: hdf5_pure::Error| e.to_string();
    let mut names: Vec<(String, u8)> = Vec::new();
    names.extend(group.groups().map_err(e)?.into_iter().map(|n| (n, 0)));
    names.extend(group.datasets().map_err(e)?.into_iter().map(|n| (n, 1)));
    names.extend(
        group
            .named_datatypes()
            .map_err(e)?
            .into_iter()
            .map(|n| (n, 2)),
    );
    names.sort();

    Ok(names
        .into_iter()
        .map(|(name, kind)| {
            let child = join(path, &name);
            let node = match kind {
                0 => group.group(&name).map(Node::Group),
                1 => group.dataset(&name).map(Node::Dataset),
                _ => group.named_datatype(&name).map(Node::Datatype),
            };
            node.map_err(e)
                .and_then(|n| describe(&child, n, false))
                .unwrap_or(Entity::Unresolved {
                    name,
                    path: child,
                    attributes: Vec::new(),
                })
        })
        .collect())
}

type AttrResult<M> = Result<M, hdf5_pure::Error>;

/// Generic over the map type: the release returns a `HashMap`, main a `BTreeMap`.
fn attributes<T, V>(types: AttrResult<T>, values: AttrResult<V>) -> Vec<Attribute>
where
    T: IntoIterator<Item = (String, Datatype)> + Default,
    V: IntoIterator<Item = (String, AttrValue)> + Default,
{
    let values: std::collections::HashMap<_, _> = values.unwrap_or_default().into_iter().collect();
    let mut out: Vec<_> = types
        .unwrap_or_default()
        .into_iter()
        .map(|(name, dt)| {
            let shape = match values.get(&name).map(values::attr_value) {
                Some((Value::List(xs), true)) => Shape::Array {
                    dims: vec![xs.len() as u64],
                },
                _ => Shape::Scalar { dims: [] },
            };
            Attribute {
                shape,
                dtype: dtype_of(&dt),
                name,
            }
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn normalize(path: &str) -> String {
    format!("/{}", path.trim_matches('/'))
}

fn join(parent: &str, name: &str) -> String {
    if parent == "/" {
        format!("/{name}")
    } else {
        format!("{parent}/{name}")
    }
}

fn leaf_name(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((_, "")) | None => "/".to_string(),
        Some((_, leaf)) => leaf.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DType;

    fn sample() -> File {
        File::from_bytes(sample_file::build()).expect("open sample")
    }

    fn dataset(file: &File, path: &str) -> (Shape, DType) {
        match entity(file, path).unwrap() {
            Entity::Dataset { shape, dtype, .. } => (shape, dtype),
            other => panic!("{path} is not a dataset: {other:?}"),
        }
    }

    fn values(file: &File, path: &str, selection: Option<&str>) -> Vec<Value> {
        match value(file, path, selection).unwrap().0 {
            Data::Values(v) => v,
            other => panic!("{path}: expected generic values, got {other:?}"),
        }
    }

    #[test]
    fn every_filter_pipeline_decodes_to_the_same_image() {
        let file = sample();
        let read = |name: &str| match value(&file, &format!("/filters/{name}"), None).unwrap().0 {
            Data::I32(v) => v.iter().map(|&x| f64::from(x)).collect::<Vec<_>>(),
            Data::F32(v) => v.iter().map(|&x| f64::from(x) * 1000.0).collect(),
            other => panic!("{name}: unexpected {other:?}"),
        };
        let expected = read("shuffle_deflate");
        assert_eq!(expected.len(), 64 * 64);
        for name in [
            "fletcher32",
            "scale_offset_int",
            "scale_offset_float",
            "lzf",
        ] {
            let got = read(name);
            let worst = got
                .iter()
                .zip(&expected)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            // Scale-offset keeps two decimals, and the integers were truncated from 1000x.
            assert!(worst <= 10.0, "{name} differs by {worst}");
        }
    }

    #[test]
    fn array_and_compound_array_types_read() {
        let file = sample();
        assert!(matches!(
            dataset(&file, "/types/vec3_f32").1,
            DType::Array { .. }
        ));
        let DType::Compound { fields } = dataset(&file, "/types/particles").1 else {
            panic!("particles is not a compound");
        };
        let names: Vec<_> = fields.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["label", "position", "charge"]);
        assert!(matches!(fields[1].1, DType::Array { .. }));

        let vectors = values(&file, "/types/vec3_f32", None);
        assert_eq!(
            vectors[3],
            Value::List(vec![Value::Num(0.5), Value::Num(0.5), Value::Num(0.5)])
        );
        let particles = values(&file, "/types/particles", None);
        assert_eq!(
            particles[1],
            Value::List(vec![
                Value::Str("proton".into()),
                Value::List(vec![Value::Num(3.0), Value::Num(4.0), Value::Num(5.0)]),
                Value::Num(1.0),
            ])
        );
    }

    #[test]
    fn index_only_selection_reads_one_bare_element() {
        let file = sample();
        assert_eq!(
            value(&file, "/types/vec3_f32", Some("1")).unwrap(),
            (
                Data::Values(vec![Value::List(vec![
                    Value::Num(0.0),
                    Value::Num(1.0),
                    Value::Num(0.0),
                ])]),
                true
            )
        );
        assert!(value(&file, "/types/particles", Some("0")).unwrap().1);
        assert!(value(&file, "/image_f32", Some("2,5")).unwrap().1);
        assert!(!value(&file, "/image_f32", Some("2,:")).unwrap().1);
        assert!(!value(&file, "/types/vec3_f32", Some("0:1")).unwrap().1);
        assert!(!value(&file, "/types/vec3_f32", None).unwrap().1);
    }

    #[test]
    fn root_lists_children_with_kinds_and_attributes() {
        let Entity::Group {
            name,
            children: Some(children),
            attributes,
            ..
        } = entity(&sample(), "/").unwrap()
        else {
            panic!("root is not a group with children");
        };
        assert_eq!(name, "/");
        let names: Vec<_> = attributes.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["calibration", "revision", "title"]);
        assert_eq!(attributes[0].shape, Shape::Array { dims: vec![3] });
        assert_eq!(attributes[1].shape, Shape::Scalar { dims: [] });
        assert!(children.iter().any(|c| matches!(c,
            Entity::Group { path, children: None, .. } if path == "/nested")));
        assert!(children.iter().any(|c| matches!(c,
            Entity::Dataset { path, .. } if path == "/cube_u16")));
    }

    #[test]
    fn nested_paths_resolve_with_or_without_leading_slash() {
        let file = sample();
        assert_eq!(
            dataset(&file, "/nested/deeper/leaf").0,
            Shape::Array { dims: vec![3] }
        );
        assert_eq!(
            dataset(&file, "nested/deeper/leaf").0,
            Shape::Array { dims: vec![3] }
        );
        assert!(entity(&file, "/missing").is_err());
    }

    #[test]
    fn datatypes_map_to_h5web_classes() {
        let file = sample();
        assert_eq!(
            dataset(&file, "/big_i64").1,
            DType::Integer {
                signed: true,
                size: 64,
                endianness: Some("little-endian")
            }
        );
        assert!(matches!(dataset(&file, "/bool").1, DType::Bool { .. }));
        let DType::Enum { mapping, .. } = dataset(&file, "/enum_u8").1 else {
            panic!("enum_u8 is not an enum");
        };
        assert_eq!(
            mapping,
            [(0, "RED".into()), (1, "GREEN".into()), (2, "BLUE".into())]
        );
        let DType::Compound { fields } = dataset(&file, "/compound").1 else {
            panic!("compound is not a compound");
        };
        let names: Vec<_> = fields.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["id", "value"]);
        assert!(matches!(
            dataset(&file, "/complex").1,
            DType::Complex { .. }
        ));
        assert!(matches!(
            dataset(&file, "/strings_vlen").1,
            DType::String { length: None, .. }
        ));
        assert!(matches!(
            dataset(&file, "/strings_fixed").1,
            DType::String {
                length: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn chunked_deflate_slice_reads_one_frame() {
        let (data, scalar) = value(&sample(), "/cube_u16", Some("3, :, :")).unwrap();
        let Data::U16(frame) = data else {
            panic!("expected u16 data")
        };
        assert!(!scalar);
        assert_eq!(frame.len(), 32 * 32);
        assert_eq!(frame[0], 3072);
    }

    #[test]
    fn scalar_and_64_bit_values() {
        let file = sample();
        assert_eq!(dataset(&file, "/scalar_f64").0, Shape::Scalar { dims: [] });
        assert_eq!(
            value(&file, "/scalar_f64", None).unwrap(),
            (Data::F64(vec![42.5]), true)
        );
        assert_eq!(
            value(&file, "/big_u64", None).unwrap().0,
            Data::U64(vec![0, u64::MAX])
        );
    }

    #[test]
    fn strings_compound_enum_and_complex_values() {
        let file = sample();
        assert_eq!(
            values(&file, "/strings_vlen", Some("2:3"))[0],
            Value::Str("ünïcödé".into())
        );
        assert_eq!(
            values(&file, "/strings_fixed", None)[1],
            Value::Str("beta".into())
        );
        assert_eq!(
            values(&file, "/compound", Some("2:3")),
            [Value::List(vec![Value::Num(3.0), Value::Num(-2.25)])]
        );
        assert_eq!(
            value(&file, "/enum_u8", None).unwrap().0,
            Data::U8(vec![0, 2, 1, 1])
        );
        assert_eq!(
            value(&file, "/bool", Some("1:3")).unwrap().0,
            Data::U8(vec![0, 1])
        );
        assert_eq!(
            values(&file, "/complex", None)[1],
            Value::List(vec![Value::Num(0.0), Value::Num(2.5)])
        );
    }

    #[test]
    fn attribute_values_and_search() {
        let file = sample();
        let attrs = attr_values(&file, "/entry/spectrum").unwrap();
        assert!(attrs.contains(&("signal".into(), Value::Str("counts".into()))));
        assert!(attrs.contains(&(
            "axes".into(),
            Value::List(vec![Value::Str("energy".into())])
        )));
        let paths = searchable_paths(&file, "/").unwrap();
        assert!(paths.contains(&"/nested/deeper/leaf".to_string()));
        assert!(paths.contains(&"/entry/spectrum/counts".to_string()));
    }
}
