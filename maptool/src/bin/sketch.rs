//! Sketches dungeons: pictures of a few to choose from, or, with a name,
//! the maps of the one chosen (`just sketch`).

use std::path::Path;

use fastrand::Rng;
use maptool::paint::{self, LOOKS};
use maptool::plan::{Plan, Wishes};
use maptool::sketch;

const USAGE: &str = "\
sketch [seed=N] [show=4] [look=mine|cave] [to=caves/deep]
       [way=9] [branches=4] [locks=1] [shortcuts=1] [floors=2] [stairs=2]
Pictures go in target/sketches, by their seeds; with to=, the maps of the
one with that seed go in game/maps.";

fn main() {
    if let Err(wrong) = run() {
        eprintln!("{wrong}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut wishes = Wishes::default();
    let (mut seed, mut show) = (1, 4);
    let mut look = &LOOKS[0];
    let mut to = None;
    for arg in std::env::args().skip(1) {
        let (name, value) = arg.split_once('=').ok_or(USAGE)?;
        let number = || value.parse::<usize>().map_err(|_| USAGE);
        match name {
            "seed" => seed = number()?,
            "show" => show = number()?,
            "way" => wishes.way = number()?.max(4),
            "branches" => wishes.branches = number()?,
            "locks" => wishes.locks = number()?,
            "shortcuts" => wishes.shortcuts = number()?,
            "floors" => wishes.floors = number()?.max(1),
            "stairs" => wishes.stairs = number()?,
            "look" => look = LOOKS.iter().find(|l| l.name == value).ok_or(USAGE)?,
            "to" => to = Some(value.to_owned()),
            _ => return Err(USAGE.into()),
        }
    }
    if wishes.floors == 1 {
        wishes.stairs = 0;
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../target/sketches");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let mut shown = 0;
    while shown < show {
        let mut rng = Rng::with_seed(seed as u64);
        let plan = Plan::grow(&wishes, &mut rng)
            .ok_or("no such dungeon found: fewer shortcuts, or a longer way?")?;
        let floors = sketch::draw(&plan, &mut rng);
        if let Some(floors) = floors {
            if let Some(to) = &to {
                for (file, map) in paint::maps(&floors, look, to)? {
                    if file.exists() {
                        return Err(format!("{} is there already", file.display()));
                    }
                    std::fs::write(&file, map).map_err(|e| e.to_string())?;
                    println!("{}", file.display());
                }
                return Ok(());
            }
            let file = folder.join(format!("{seed}.png"));
            paint::picture(&floors, look, &file)?;
            println!(
                "{}: {} rooms, {} to walk through to the end",
                file.display(),
                plan.rooms.len(),
                plan.least_walk().unwrap_or(0) + 1
            );
            shown += 1;
        }
        seed += 1;
    }
    Ok(())
}
