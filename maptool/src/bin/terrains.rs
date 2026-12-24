//! Writes the terrain sets of Tiled's terrain brush into the tilesets
//! (`just terrains`).

fn main() {
    match maptool::terrains::tilesets() {
        Ok(files) => {
            for file in files.iter().filter(|f| f.old != f.new) {
                std::fs::write(&file.path, &file.new).expect("can't write a tileset");
                println!("{}", file.path.display());
            }
        }
        Err(wrong) => {
            eprintln!("{wrong}");
            std::process::exit(1);
        }
    }
}
