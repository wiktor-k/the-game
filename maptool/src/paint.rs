//! A drawn plan in the pack's tiles: as a picture to choose from, and as
//! maps for Tiled.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::plan::Spell;
use crate::sketch::{Floor, Mark, Side};
use crate::terrains::{PATH, Picture};

const TILE: usize = 16;

/// A tile by its tileset, column and row.
type Tile = (&'static str, usize, usize);

/// What a dungeon is made of.
pub struct Look {
    pub name: &'static str,
    /// Where the floor's [`PATH`] lies.
    floor: Tile,
    /// The walls' upper left tile: three wide, the lower row two below it.
    wall: Tile,
    /// The column of a wall a tile wide, in the same rows.
    pillar: usize,
    /// The ladder's upper tile, its lower one two below it.
    ladder: Tile,
    music: &'static str,
}

pub const LOOKS: &[Look] = &[
    Look {
        name: "mine",
        floor: ("interior-floor", 0, 12),
        wall: ("relief", 4, 5),
        pillar: 8,
        ladder: ("relief-detail", 3, 3),
        music: "2 - The Cave",
    },
    Look {
        name: "cave",
        floor: ("interior-floor", 11, 12),
        wall: ("harbour", 4, 0),
        pillar: 3,
        ladder: ("harbour", 8, 0),
        music: "18 - Aquatic",
    },
];

/// What's round the rooms.
const ROCK: Tile = ("wall-simple", 0, 5);
const SOLID: Tile = ("collision", 0, 0);

/// The layers of a map, from below, by name.
const LAYERS: [&str; 4] = ["ground", "walls", "decor", "collision"];

/// A floor in tiles, a layer after another.
struct Painted {
    layers: [Vec<Option<Tile>>; LAYERS.len()],
}

fn painted(floor: &Floor, look: &Look) -> Painted {
    let mut layers = [const { Vec::new() }; LAYERS.len()];
    for i in 0..floor.width * floor.height {
        let (x, y) = ((i % floor.width) as isize, (i / floor.width) as isize);
        let ground = |dx: isize, dy: isize| floor.is_ground(x + dx, y + dy);
        let is_ground = ground(0, 0);
        // The way in goes on past the edge.
        let edge = floor.entrance.is_some() && y + 1 == floor.height as isize;
        let below = |dx: isize| ground(dx, 1) || edge && ground(dx, 0);
        let sides = [
            ground(0, -1),
            ground(0, -1) && ground(1, 0) && ground(1, -1),
            ground(1, 0),
            below(0) && ground(1, 0) && below(1),
            below(0),
            below(0) && ground(-1, 0) && below(-1),
            ground(-1, 0),
            ground(0, -1) && ground(-1, 0) && ground(-1, -1),
        ];
        layers[0].push(Some(if is_ground {
            let (px, py) = PATH.tile(sides).unwrap_or((1, 1));
            (look.floor.0, look.floor.1 + px, look.floor.2 + py)
        } else {
            ROCK
        }));
        // Walls stand on the ground below them, two tiles high.
        let wall = |dx: isize| match () {
            _ if ground(dx, 0) => None,
            _ if ground(dx, 1) => Some(2),
            _ if ground(dx, 2) => Some(0),
            _ => None,
        };
        layers[1].push(wall(0).map(|row| {
            let (left, right) = (wall(-1) == Some(row), wall(1) == Some(row));
            let column = match (left, right) {
                (true, true) => look.wall.1 + 1,
                (false, true) => look.wall.1,
                (true, false) => look.wall.1 + 2,
                (false, false) => look.pillar,
            };
            (look.wall.0, column, look.wall.2 + row)
        }));
        layers[2].push(None);
        layers[3].push((!is_ground).then_some(SOLID));
    }
    for &(x, y, mark) in &floor.marks {
        let i = y * floor.width + x;
        let (name, column, row) = look.ladder;
        match mark {
            Mark::Up(_) => {
                layers[2][i - floor.width] = Some(look.ladder);
                layers[2][i] = Some((name, column, row + 2));
                layers[3][i] = None;
            }
            Mark::Door(_) => layers[2][i] = Some(("dungeon", 0, 0)),
            Mark::Bolt => layers[2][i] = Some(("relief-detail", 1, 4)),
            Mark::Down(_) => layers[2][i] = Some(("dungeon", 2, 3)),
            Mark::Hole => layers[2][i] = Some(("hole", 3, 3)),
            Mark::Landing => layers[2][i] = Some(("relief-detail", 0, 5)),
            _ => {}
        }
        if matches!(mark, Mark::Door(_) | Mark::Bolt) {
            layers[3][i] = Some(SOLID);
        }
    }
    Painted { layers }
}

/// The mark's picture, a file in the pack, for one that isn't a tile.
fn icon(mark: Mark) -> Option<&'static str> {
    Some(match mark {
        Mark::Monster => "Items/Object/Skull.png",
        Mark::Rest => "Items/Potion/Heart.png",
        Mark::Key(_) => "Items/Treasure/SilverKey.png",
        Mark::Treasure => "Items/Treasure/LittleTreasureChest.png",
        Mark::Spell(Spell::Fire) => "Items/Object/ScrollFire.png",
        Mark::Spell(Spell::Ice) => "Items/Object/ScrollIce.png",
        Mark::Spell(Spell::Rock) => "Items/Object/ScrollRock.png",
        Mark::Spell(Spell::Care) => "Items/Object/ScrollPlant.png",
        Mark::Arrow(_) => "Ui/Arrow.png",
        Mark::End => "Items/Treasure/GoldCup.png",
        _ => return None,
    })
}

fn game() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../game")
}

/// The tilesets of some tiles, read once each.
struct Tilesets(Vec<(&'static str, tiled::Tileset, Picture)>);

impl Tilesets {
    fn get(
        &mut self,
        name: &'static str,
    ) -> Result<&(&'static str, tiled::Tileset, Picture), String> {
        let at = match self.0.iter().position(|(n, ..)| *n == name) {
            Some(at) => at,
            None => {
                let path = game().join(format!("maps/tilesets/{name}.tsx"));
                let tileset =
                    (tiled::Loader::new().load_tsx_tileset(&path)).map_err(|e| e.to_string())?;
                let image = tileset
                    .image
                    .as_ref()
                    .ok_or("a tileset without a picture")?;
                let picture = Picture::read(&image.source)?;
                self.0.push((name, tileset, picture));
                self.0.len() - 1
            }
        };
        Ok(&self.0[at])
    }
}

/// A picture of the floors, side by side, written to `file`.
pub fn picture(floors: &[Floor], look: &Look, file: &Path) -> Result<(), String> {
    const GAP: usize = 8;
    let width = floors.iter().map(|f| f.width * TILE + GAP).sum::<usize>() - GAP;
    let height = floors.iter().map(|f| f.height * TILE).max().unwrap_or(0);
    let mut canvas = Picture::new(width, height);
    let mut tilesets = Tilesets(Vec::new());
    let mut left = 0;
    for floor in floors {
        let painted = painted(floor, look);
        // All but the collision.
        for layer in &painted.layers[..LAYERS.len() - 1] {
            for (i, tile) in layer.iter().enumerate() {
                let Some((name, column, row)) = *tile else {
                    continue;
                };
                let (_, _, picture) = tilesets.get(name)?;
                let at = (left + i % floor.width * TILE, i / floor.width * TILE);
                canvas.stamp(
                    at,
                    picture,
                    (column * TILE, row * TILE),
                    (TILE, TILE),
                    |x, y| (x, y),
                );
            }
        }
        for &(x, y, mark) in &floor.marks {
            let Some(file) = icon(mark) else {
                continue;
            };
            let picture = Picture::read(&game().join("assets/ninja-adventure").join(file))?;
            // The chest's open one is beside it.
            let size = (picture.width.min(24), picture.pixels.len() / picture.width);
            let size = if mark == Mark::Treasure {
                (TILE, size.1)
            } else {
                size
            };
            let middle =
                |tile: usize, size: usize| (tile * TILE + TILE / 2).saturating_sub(size / 2);
            let at = (left + middle(x, size.0), middle(y, size.1));
            let last = (size.0 - 1, size.1 - 1);
            // The arrow is square, and points down.
            canvas.stamp(at, &picture, (0, 0), size, |x, y| match mark {
                Mark::Arrow(Side::Up) => (x, last.1 - y),
                Mark::Arrow(Side::Right) => (y, x),
                Mark::Arrow(Side::Left) => (y, last.0 - x),
                _ => (x, y),
            });
        }
        left += floor.width * TILE + GAP;
    }
    canvas.write(file)
}

/// The mark's name on the map, an object of the `sketch` layer to put the
/// real thing in place of; the tiles show the rest.
fn label_of(mark: Mark) -> Option<String> {
    Some(match mark {
        Mark::Monster => "monster".into(),
        Mark::Rest => "rest".into(),
        Mark::Key(n) => format!("key {}", n + 1),
        Mark::Door(n) => format!("door {}", n + 1),
        Mark::Treasure => "treasure".into(),
        Mark::Spell(spell) => format!("needs {spell:?}"),
        Mark::Bolt => "bolt".into(),
        Mark::End => "end".into(),
        Mark::Arrow(_) | Mark::Down(_) | Mark::Up(_) | Mark::Hole | Mark::Landing => return None,
    })
}

/// The floors as maps, `to` in `game/maps/` and beside it `to-2` and so on;
/// their ladders and holes lead to each other. Gives the files and what
/// goes in them.
pub fn maps(floors: &[Floor], look: &Look, to: &str) -> Result<Vec<(PathBuf, String)>, String> {
    let (folder, name) = to.rsplit_once('/').unwrap_or(("", to));
    let up = "../".repeat(folder.split('/').filter(|f| !f.is_empty()).count());
    let id = |floor: usize| match floor {
        0 => name.to_owned(),
        _ => format!("{name}-{}", floor + 1),
    };
    let mut tilesets = Tilesets(Vec::new());
    let mut files = Vec::new();
    for (n, floor) in floors.iter().enumerate() {
        let painted = painted(floor, look);
        let mut used: Vec<&'static str> = Vec::new();
        for (name, ..) in painted.layers.iter().flatten().flatten() {
            if !used.contains(name) {
                used.push(name);
            }
        }
        let mut first = Vec::new();
        let mut next = 1;
        for &name in &used {
            let (_, tileset, _) = tilesets.get(name)?;
            first.push((name, next, tileset.columns as usize));
            next += tileset.tilecount as usize;
        }
        let mut map = Map::default();
        let (width, height) = (floor.width, floor.height);
        let mut out = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <map version=\"1.10\" tiledversion=\"1.11.0\" orientation=\"orthogonal\" renderorder=\"right-down\" \
             width=\"{width}\" height=\"{height}\" tilewidth=\"{TILE}\" tileheight=\"{TILE}\" infinite=\"0\" \
             nextlayerid=\"{}\" nextobjectid=\"1000\">\n \
             <properties>\n  <property name=\"music\" value=\"{}\"/>\n </properties>\n",
            LAYERS.len() + 3,
            look.music
        );
        for (name, gid, _) in &first {
            let _ = writeln!(
                out,
                " <tileset firstgid=\"{gid}\" source=\"{up}tilesets/{name}.tsx\"/>"
            );
        }
        for (i, (name, layer)) in LAYERS.iter().zip(&painted.layers).enumerate() {
            let opacity = if *name == "collision" {
                " opacity=\"0.5\""
            } else {
                ""
            };
            let rows: Vec<String> = (layer.chunks(width))
                .map(|row| {
                    let gids = row.iter().map(|tile| match tile {
                        Some((name, column, row)) => (first.iter().find(|f| f.0 == *name))
                            .map_or(0, |(_, gid, columns)| gid + row * columns + column),
                        None => 0,
                    });
                    gids.map(|gid| gid.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                })
                .collect();
            let _ = write!(
                out,
                " <layer id=\"{}\" name=\"{name}\" width=\"{width}\" height=\"{height}\"{opacity}>\n  \
                 <data encoding=\"csv\">\n{}\n</data>\n </layer>\n",
                i + 1,
                rows.join(",\n")
            );
        }
        if let Some((x, y)) = floor.entrance {
            map.point(
                "entrance",
                (x * TILE + TILE, y * TILE - TILE / 2),
                Some("up"),
            );
        }
        for &(x, y, mark) in &floor.marks {
            // Just below the tile, in the middle.
            let under = (x * TILE + TILE / 2, (y + 1) * TILE + TILE - 2);
            match mark {
                Mark::Down(link) => {
                    map.warp(
                        &format!("down-{link}"),
                        (x, y),
                        &id(n + 1),
                        &format!("ladder-{link}"),
                    );
                    map.point(&format!("hatch-{link}"), under, Some("down"));
                }
                Mark::Up(link) => {
                    map.warp(
                        &format!("up-{link}"),
                        (x, y),
                        &id(n - 1),
                        &format!("hatch-{link}"),
                    );
                    map.point(&format!("ladder-{link}"), under, Some("down"));
                }
                Mark::Hole => map.warp("hole", (x, y), &id(n + 1), "landing"),
                Mark::Landing => map.point("landing", under, None),
                _ => {}
            }
        }
        let marks = floor
            .marks
            .iter()
            .filter_map(|&(x, y, mark)| Some((x, y, label_of(mark)?)));
        let mut sketch = Map {
            objects: String::new(),
            next: map.next,
        };
        for (x, y, label) in marks {
            // Across a way it's one mark over both its tiles.
            let same = |x: usize, y: usize| {
                let there = |m: &&(usize, usize, Mark)| (m.0, m.1) == (x, y);
                let mark = floor.marks.iter().find(there);
                mark.is_some_and(|m| m.2.is_shut() && label_of(m.2) == Some(label.clone()))
            };
            if same(x.wrapping_sub(1), y) || same(x, y.wrapping_sub(1)) {
                continue;
            }
            let size = (
                1 + usize::from(same(x + 1, y)),
                1 + usize::from(same(x, y + 1)),
            );
            sketch.area(&label, (x, y), size, "");
        }
        let _ = write!(
            out,
            " <objectgroup id=\"{}\" name=\"objects\">\n{} </objectgroup>\n \
             <objectgroup id=\"{}\" name=\"sketch\">\n{} </objectgroup>\n</map>\n",
            LAYERS.len() + 1,
            map.objects,
            LAYERS.len() + 2,
            sketch.objects
        );
        let file = game()
            .join("maps")
            .join(folder)
            .join(format!("{}.tmx", id(n)));
        files.push((file, out));
    }
    Ok(files)
}

/// Objects as Tiled writes them, numbered.
#[derive(Default)]
struct Map {
    objects: String,
    next: usize,
}

impl Map {
    fn point(&mut self, name: &str, (x, y): (usize, usize), facing: Option<&str>) {
        self.next += 1;
        let facing = facing.map_or(String::new(), |facing| {
            format!(
                "   <properties>\n    <property name=\"facing\" value=\"{facing}\"/>\n   </properties>\n"
            )
        });
        let _ = write!(
            self.objects,
            "  <object id=\"{}\" name=\"{name}\" x=\"{x}\" y=\"{y}\">\n{facing}   <point/>\n  </object>\n",
            self.next
        );
    }

    /// A tile that leads to `point` on `map`.
    fn warp(&mut self, name: &str, at: (usize, usize), map: &str, point: &str) {
        let properties = format!(
            "   <properties>\n    <property name=\"map\" value=\"{map}\"/>\n    \
             <property name=\"to\" value=\"{point}\"/>\n   </properties>\n"
        );
        self.area(name, at, (1, 1), &properties);
    }

    /// A rectangle, in tiles.
    fn area(
        &mut self,
        name: &str,
        (x, y): (usize, usize),
        (width, height): (usize, usize),
        properties: &str,
    ) {
        self.next += 1;
        let [x, y, width, height] = [x, y, width, height].map(|v| v * TILE);
        let _ = writeln!(
            self.objects,
            "  <object id=\"{}\" name=\"{name}\" x=\"{x}\" y=\"{y}\" width=\"{width}\" height=\"{height}\"{}",
            self.next,
            match properties {
                "" => "/>".to_owned(),
                _ => format!(">\n{properties}  </object>"),
            }
        );
    }
}

#[cfg(test)]
mod tests {
    use fastrand::Rng;

    use super::*;
    use crate::plan::{Plan, Wishes};

    /// Ladders and holes lead to points on the other floors' maps, and every
    /// layer has a tile, or none, for each cell.
    #[test]
    fn maps_lead_to_each_other() {
        for look in LOOKS {
            let mut rng = Rng::with_seed(5);
            let plan = Plan::grow(&Wishes::default(), &mut rng).unwrap();
            let floors = crate::sketch::draw(&plan, &mut rng).unwrap();
            let maps = maps(&floors, look, "caves/deep").unwrap();
            assert!(maps[1].0.ends_with("caves/deep-2.tmx"));
            let after = |text: &str, what: &str| -> Vec<String> {
                (text.split(what).skip(1))
                    .filter_map(|rest| Some(rest.split('"').next()?.to_owned()))
                    .collect()
            };
            let mut ladders = 0;
            for ((_, map), floor) in maps.iter().zip(&floors) {
                let to = after(map, "name=\"to\" value=\"");
                for (id, point) in after(map, "name=\"map\" value=\"").iter().zip(to) {
                    let there = maps
                        .iter()
                        .find(|(file, _)| file.ends_with(format!("{id}.tmx")));
                    let there = &there.expect("no such map").1;
                    assert!(there.contains(&format!("name=\"{point}\"")), "{id} {point}");
                    ladders += 1;
                }
                for layer in map.split("<data encoding=\"csv\">").skip(1) {
                    let cells = layer.split("</data>").next().unwrap();
                    let cells = cells.split(',').filter(|c| !c.trim().is_empty()).count();
                    assert_eq!(cells, floor.width * floor.height);
                }
            }
            assert!(ladders >= 4, "two up, two down");
        }
    }
}
