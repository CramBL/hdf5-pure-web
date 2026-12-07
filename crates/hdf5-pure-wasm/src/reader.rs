//! Navigation of an open file into H5Web entities, independent of JS.

use std::collections::HashMap;

use hdf5_pure::{AttrValue, Dataset, Datatype, File, Group};

use crate::model::{Attribute, Entity, Shape, dtype_of, filter_of};
use crate::slice::parse_selection;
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

/// Returns the selected values and whether the dataset is scalar.
pub fn value(file: &File, path: &str, selection: Option<&str>) -> Result<(Data, bool), String> {
    let Node::Dataset(ds) = resolve(file, &normalize(path))? else {
        return Err(format!("{path} is not a dataset"));
    };
    let shape = ds.shape().map_err(|e| e.to_string())?;
    let (start, count) = parse_selection(&shape, selection)?;
    Ok((values::read(&ds, &start, &count)?, shape.is_empty()))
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
                .map(|f| filter_of(f.id(), f.name()))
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

type AttrResult<T> = Result<HashMap<String, T>, hdf5_pure::Error>;

fn attributes(types: AttrResult<Datatype>, values: AttrResult<AttrValue>) -> Vec<Attribute> {
    let values = values.unwrap_or_default();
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
