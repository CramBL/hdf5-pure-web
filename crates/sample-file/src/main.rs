fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "public/samples/sample.h5".into());
    if let Some(dir) = std::path::Path::new(&path).parent() {
        std::fs::create_dir_all(dir).expect("create output directory");
    }
    std::fs::write(&path, sample_file::build()).expect("write sample file");
    println!("wrote {path}");
}
