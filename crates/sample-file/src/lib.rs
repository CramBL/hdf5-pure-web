//! One HDF5 file exercising what the viewer must handle: nested groups, attributes,
//! 1D, 2D and 3D numbers, chunking + deflate, strings, 64-bit integers, compound, enum,
//! boolean, complex, one dataset per compression filter, array and nested compound types,
//! and a NeXus `NXdata` group.

use std::num::NonZeroU32;

use hdf5_pure::{
    ArrayType, AttrValue, CharacterSet, CompoundTypeBuilder, Datatype, DeflateLevel,
    EnumTypeBuilder, FileBuilder, ScaleOffset, StringPadding, StringType,
};

pub fn build() -> Vec<u8> {
    let mut f = FileBuilder::new();
    f.set_attr("title", AttrValue::String("hdf5-pure-web sample".into()));
    f.set_attr("revision", AttrValue::I32(3));
    f.set_attr("calibration", AttrValue::F64Array(vec![0.5, 1.0, 2.0]));

    let line: Vec<f64> = (0..1000).map(|i| (f64::from(i) / 50.0).sin()).collect();
    f.create_dataset("line_f64")
        .with_data(&line)
        .set_attr("units", AttrValue::String("volt".into()));
    f.create_dataset("ramp_i32")
        .with_data(&(0..100).collect::<Vec<_>>());
    f.create_dataset("image_f32")
        .with_data(&image(128, 96))
        .with_shape(&[96, 128]);
    f.create_dataset("cube_u16")
        .with_data(
            &(0..8 * 32 * 32)
                .map(|i| (i % 4099) as u16)
                .collect::<Vec<_>>(),
        )
        .with_shape(&[8, 32, 32])
        .with_chunks(&[1, 32, 32])
        .with_deflate(DeflateLevel::Six);
    f.create_dataset("big_i64")
        .with_data(&[i64::MIN, -1, 0, 1, i64::MAX]);
    f.create_dataset("big_u64").with_data(&[0, u64::MAX]);
    f.create_dataset("scalar_f64")
        .with_data(&[42.5])
        .with_shape(&[]);

    f.create_dataset("strings_fixed")
        .with_strings(&["alpha", "beta", "gamma"])
        .expect("fixed strings");
    f.create_dataset("strings_vlen").with_vlen_strings(&[
        "short",
        "a somewhat longer string",
        "ünïcödé",
    ]);

    let compound = CompoundTypeBuilder::new()
        .i32_field("id")
        .f64_field("value")
        .build()
        .expect("compound type");
    let mut raw = Vec::new();
    for (id, value) in [(1i32, 0.5f64), (2, 1.5), (3, -2.25)] {
        raw.extend_from_slice(&id.to_le_bytes());
        raw.extend_from_slice(&value.to_le_bytes());
    }
    f.create_dataset("compound")
        .with_compound_data(compound.into(), raw, 3);

    let colour = EnumTypeBuilder::u8_based()
        .u8_value("RED", 0)
        .u8_value("GREEN", 1)
        .u8_value("BLUE", 2)
        .build()
        .expect("enum type");
    f.create_dataset("enum_u8")
        .with_enum_u8_data(colour.into(), &[0, 2, 1, 1]);
    let boolean = EnumTypeBuilder::u8_based()
        .u8_value("FALSE", 0)
        .u8_value("TRUE", 1)
        .build()
        .expect("bool type");
    f.create_dataset("bool")
        .with_enum_u8_data(boolean.into(), &[1, 0, 1]);
    f.create_dataset("complex")
        .with_complex64_data(&[(1.0, -1.0), (0.0, 2.5)]);

    add_filters(&mut f);
    add_array_types(&mut f);

    let mut nested = f.create_group("nested");
    nested.set_attr(
        "description",
        AttrValue::String("a group inside a group".into()),
    );
    let mut deeper = nested.create_group("deeper");
    deeper.create_dataset("leaf").with_data(&[1.0, 2.0, 3.0]);
    nested.add_group(deeper.finish());
    f.add_group(nested.finish());

    let mut entry = f.create_group("entry");
    entry.set_attr("NX_class", AttrValue::String("NXentry".into()));
    entry.set_attr("default", AttrValue::String("spectrum".into()));
    let mut data = entry.create_group("spectrum");
    data.set_attr("NX_class", AttrValue::String("NXdata".into()));
    data.set_attr("signal", AttrValue::String("counts".into()));
    data.set_attr("axes", AttrValue::StringArray(vec!["energy".into()]));
    let energy: Vec<f64> = (0..200).map(|i| 100.0 + f64::from(i) * 0.5).collect();
    let counts: Vec<f64> = energy
        .iter()
        .map(|e| 1000.0 * (-((e - 150.0) / 8.0).powi(2)).exp() + 20.0)
        .collect();
    data.create_dataset("energy")
        .with_data(&energy)
        .set_attr("units", AttrValue::String("eV".into()));
    data.create_dataset("counts").with_data(&counts);
    entry.add_group(data.finish());
    f.add_group(entry.finish());

    f.finish().expect("sample file")
}

fn image(width: usize, height: usize) -> Vec<f32> {
    (0..width * height)
        .map(|i| {
            let (x, y) = ((i % width) as f32 / 16.0, (i / width) as f32 / 12.0);
            x.sin() * y.cos()
        })
        .collect()
}

/// One chunked dataset per filter pipeline, all holding the same smooth image.
fn add_filters(f: &mut FileBuilder) {
    const SIDE: usize = 64;
    let floats = image(SIDE, SIDE);
    let ints: Vec<i32> = floats.iter().map(|v| (v * 1000.0) as i32).collect();
    let shape = [SIDE as u64, SIDE as u64];
    let chunks = [16, 16];

    let mut group = f.create_group("filters");
    group.set_attr(
        "description",
        AttrValue::String("one dataset per filter pipeline".into()),
    );
    group
        .create_dataset("shuffle_deflate")
        .with_data(&ints)
        .with_shape(&shape)
        .with_chunks(&chunks)
        .with_shuffle()
        .with_deflate(DeflateLevel::Nine);
    group
        .create_dataset("fletcher32")
        .with_data(&ints)
        .with_shape(&shape)
        .with_chunks(&chunks)
        .with_fletcher32();
    group
        .create_dataset("scale_offset_int")
        .with_data(&ints)
        .with_shape(&shape)
        .with_chunks(&chunks)
        .with_scale_offset(ScaleOffset::Integer(0));
    group
        .create_dataset("scale_offset_float")
        .with_data(&floats)
        .with_shape(&shape)
        .with_chunks(&chunks)
        .with_scale_offset(ScaleOffset::FloatDScale(2));
    group
        .create_dataset("lzf")
        .with_data(&floats)
        .with_shape(&shape)
        .with_chunks(&chunks)
        .with_lzf();
    f.add_group(group.finish());
}

/// Fixed-size array elements, and a compound with array and fixed-string members.
fn add_array_types(f: &mut FileBuilder) {
    let mut group = f.create_group("types");

    let vectors: Vec<u8> = [
        [1.0f32, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.5, 0.5, 0.5],
    ]
    .iter()
    .flatten()
    .flat_map(|v| v.to_le_bytes())
    .collect();
    group
        .create_dataset("vec3_f32")
        .with_array_data(Datatype::f32(), &[3], vectors, 4);

    let label = Datatype::from(StringType::new(
        NonZeroU32::new(8).expect("nonzero"),
        StringPadding::NullPad,
        CharacterSet::Ascii,
    ));
    let particle = CompoundTypeBuilder::new()
        .field("label", label)
        .field(
            "position",
            Datatype::from(ArrayType::new(Datatype::f32(), vec![3]).expect("array type")),
        )
        .i32_field("charge")
        .build()
        .expect("particle type");
    let mut raw = Vec::new();
    for (name, pos, charge) in [
        ("electron", [0.0f32, 1.0, 2.0], -1i32),
        ("proton", [3.0, 4.0, 5.0], 1),
    ] {
        let mut label = [0u8; 8];
        label[..name.len().min(8)].copy_from_slice(&name.as_bytes()[..name.len().min(8)]);
        raw.extend_from_slice(&label);
        raw.extend(pos.iter().flat_map(|v| v.to_le_bytes()));
        raw.extend_from_slice(&charge.to_le_bytes());
    }
    group
        .create_dataset("particles")
        .with_compound_data(particle.into(), raw, 2);

    f.add_group(group.finish());
}
