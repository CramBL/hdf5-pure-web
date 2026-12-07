//! One HDF5 file exercising what the viewer must handle: nested groups, attributes,
//! 1D, 2D and 3D numbers, chunking + deflate, strings, 64-bit integers, compound, enum,
//! boolean, complex and a NeXus `NXdata` group.

use hdf5_pure::{AttrValue, CompoundTypeBuilder, DeflateLevel, EnumTypeBuilder, FileBuilder};

pub fn build() -> Vec<u8> {
    let mut f = FileBuilder::new();
    f.set_attr("title", AttrValue::String("hdf5-pure-web sample".into()));
    f.set_attr("revision", AttrValue::I32(3));
    f.set_attr("calibration", AttrValue::F64Array(vec![0.5, 1.0, 2.0]));

    let line: Vec<f64> = (0..1000).map(|i| (f64::from(i) / 50.0).sin()).collect();
    f.create_dataset("line_f64")
        .with_f64_data(&line)
        .set_attr("units", AttrValue::String("volt".into()));
    f.create_dataset("ramp_i32")
        .with_i32_data(&(0..100).collect::<Vec<_>>());
    f.create_dataset("image_f32")
        .with_f32_data(&image(128, 96))
        .with_shape(&[96, 128]);
    f.create_dataset("cube_u16")
        .with_u16_data(
            &(0..8 * 32 * 32)
                .map(|i| (i % 4099) as u16)
                .collect::<Vec<_>>(),
        )
        .with_shape(&[8, 32, 32])
        .with_chunks(&[1, 32, 32])
        .with_deflate(DeflateLevel::Six);
    f.create_dataset("big_i64")
        .with_i64_data(&[i64::MIN, -1, 0, 1, i64::MAX]);
    f.create_dataset("big_u64").with_u64_data(&[0, u64::MAX]);
    f.create_dataset("scalar_f64")
        .with_f64_data(&[42.5])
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
        .with_compound_data(compound, raw, 3);

    let colour = EnumTypeBuilder::u8_based()
        .u8_value("RED", 0)
        .u8_value("GREEN", 1)
        .u8_value("BLUE", 2)
        .build()
        .expect("enum type");
    f.create_dataset("enum_u8")
        .with_enum_u8_data(colour, &[0, 2, 1, 1]);
    let boolean = EnumTypeBuilder::u8_based()
        .u8_value("FALSE", 0)
        .u8_value("TRUE", 1)
        .build()
        .expect("bool type");
    f.create_dataset("bool")
        .with_enum_u8_data(boolean, &[1, 0, 1]);
    f.create_dataset("complex")
        .with_complex64_data(&[(1.0, -1.0), (0.0, 2.5)]);

    let mut nested = f.create_group("nested");
    nested.set_attr(
        "description",
        AttrValue::String("a group inside a group".into()),
    );
    let mut deeper = nested.create_group("deeper");
    deeper
        .create_dataset("leaf")
        .with_f64_data(&[1.0, 2.0, 3.0]);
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
        .with_f64_data(&energy)
        .set_attr("units", AttrValue::String("eV".into()));
    data.create_dataset("counts").with_f64_data(&counts);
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
